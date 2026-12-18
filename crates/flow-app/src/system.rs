//! Hands a schedule to the system: Task Scheduler on Windows, launchd on macOS,
//! cron elsewhere. What is written is built by pure functions.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::schedule::When;

/// The command to start, as the scheduler needs to know it.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Used by launchd and cron, whose own environment is nearly empty.
    pub env: Vec<(String, String)>,
}

pub trait Scheduler {
    /// `folder` is the schedule's own, for any file the system wants.
    fn install(&self, job: &Job, when: &When, folder: &Path) -> io::Result<()>;
    fn remove(&self, id: &str) -> io::Result<()>;
}

pub struct SystemScheduler;

impl Scheduler for SystemScheduler {
    fn install(&self, job: &Job, when: &When, folder: &Path) -> io::Result<()> {
        let program = job.program.display().to_string();
        let breaks_a_line = |text: &String| text.chars().any(char::is_control);
        if breaks_a_line(&program)
            || job.args.iter().any(breaks_a_line)
            || job.env.iter().any(|(_, value)| breaks_a_line(value))
        {
            return Err(io::Error::other("a path or value contains a line break"));
        }
        if cfg!(windows) {
            let file = folder.join("task.xml");
            // Task Scheduler reads UTF-16.
            let mut bytes = vec![0xFF, 0xFE];
            bytes.extend(
                task_xml(job, when)
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            );
            fs::write(&file, bytes)?;
            run(command("schtasks")
                .args(["/Create", "/TN", &task_name(&job.id), "/XML"])
                .arg(file)
                .arg("/F"))
        } else if cfg!(target_os = "macos") {
            let file = agent_file(&job.id)?;
            if let Some(parent) = file.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&file, launch_agent(job, when))?;
            run(command("launchctl").args(["load", "-w"]).arg(file))
        } else {
            let table = crontab_with(&read_crontab()?, &cron_line(job, when), &job.id);
            write_crontab(&table)
        }
    }

    fn remove(&self, id: &str) -> io::Result<()> {
        if cfg!(windows) {
            let name = task_name(id);
            let removed = run(command("schtasks").args(["/Delete", "/TN", &name, "/F"]));
            // Already gone is as good as removed.
            match removed {
                Err(e) if run(command("schtasks").args(["/Query", "/TN", &name])).is_ok() => Err(e),
                _ => Ok(()),
            }
        } else if cfg!(target_os = "macos") {
            let file = agent_file(id)?;
            if !file.exists() {
                return Ok(());
            }
            let _ = run(command("launchctl").args(["unload", "-w"]).arg(&file));
            fs::remove_file(file)
        } else {
            let table = read_crontab()?;
            write_crontab(&crontab_without(&table, id))
        }
    }
}

fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    // The app has no console, and must not flash one.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    command.stdin(Stdio::null());
    command
}

fn run(command: &mut Command) -> io::Result<()> {
    let out = command.output()?;
    if out.status.success() {
        return Ok(());
    }
    let said = match out.stderr.is_empty() {
        true => out.stdout,
        false => out.stderr,
    };
    Err(io::Error::other(
        String::from_utf8_lossy(&said).trim().to_string(),
    ))
}

/// The folder name in Task Scheduler is the one from before the app was called Noon, so
/// schedules made earlier are still found, changed and removed.
fn task_name(id: &str) -> String {
    format!(r"FlowAgent\{id}")
}

fn agent_file(id: &str) -> io::Result<PathBuf> {
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home folder"))?;
    Ok(home.join(format!("Library/LaunchAgents/dev.flowagent.{id}.plist")))
}

fn read_crontab() -> io::Result<String> {
    let out = command("crontab").arg("-l").output()?;
    let error = String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else if error.contains("no crontab") {
        Ok(String::new())
    } else {
        // Writing over a table that could not be read would lose it.
        Err(io::Error::other(error.trim().to_string()))
    }
}

fn write_crontab(table: &str) -> io::Result<()> {
    let mut child = command("crontab").arg("-").stdin(Stdio::piped()).spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(table.as_bytes())?;
    }
    match child.wait()?.success() {
        true => Ok(()),
        false => Err(io::Error::other("crontab did not accept the new table")),
    }
}

/// A task that also runs on battery, and catches up after the computer was off.
pub fn task_xml(job: &Job, when: &When) -> String {
    let (start, trigger) = match *when {
        When::Hours { hours } => (
            "00:00".to_string(),
            format!(
                "<Repetition><Interval>PT{hours}H</Interval><Duration>P1D</Duration></Repetition>\n      <ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>"
            ),
        ),
        When::Day { hour, minute } => (
            format!("{hour:02}:{minute:02}"),
            "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>".to_string(),
        ),
        When::Week { day, hour, minute } => {
            let day = [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ][usize::from(day % 7)];
            (
                format!("{hour:02}:{minute:02}"),
                format!("<ScheduleByWeek><DaysOfWeek><{day} /></DaysOfWeek><WeeksInterval>1</WeeksInterval></ScheduleByWeek>"),
            )
        }
    };
    let program = xml(&job.program.display().to_string());
    let args: Vec<String> = job.args.iter().map(|arg| windows_arg(arg)).collect();
    let args = xml(&args.join(" "));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Runs a Noon flow</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <StartBoundary>2026-01-01T{start}:00</StartBoundary>
      <Enabled>true</Enabled>
      {trigger}
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT6H</ExecutionTimeLimit>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{program}</Command>
      <Arguments>{args}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

pub fn launch_agent(job: &Job, when: &When) -> String {
    let number = |key: &str, value: u8| format!("<key>{key}</key><integer>{value}</integer>");
    let times = match *when {
        // No hour at all means every hour.
        When::Hours { hours: 1 } => format!("<dict>{}</dict>", number("Minute", 0)),
        When::Hours { hours } => {
            let each: String = (0..24)
                .step_by(usize::from(hours.max(1)))
                .map(|hour| {
                    format!(
                        "<dict>{}{}</dict>",
                        number("Hour", hour),
                        number("Minute", 0)
                    )
                })
                .collect();
            format!("<array>{each}</array>")
        }
        When::Day { hour, minute } => format!(
            "<dict>{}{}</dict>",
            number("Hour", hour),
            number("Minute", minute)
        ),
        When::Week { day, hour, minute } => format!(
            "<dict>{}{}{}</dict>",
            number("Weekday", day),
            number("Hour", hour),
            number("Minute", minute)
        ),
    };
    let strings: String = std::iter::once(job.program.display().to_string())
        .chain(job.args.iter().cloned())
        .map(|arg| format!("    <string>{}</string>\n", xml(&arg)))
        .collect();
    let env: String = job
        .env
        .iter()
        .map(|(key, value)| format!("<key>{}</key><string>{}</string>", xml(key), xml(value)))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>dev.flowagent.{id}</string>
  <key>ProgramArguments</key>
  <array>
{strings}  </array>
  <key>EnvironmentVariables</key>
  <dict>{env}</dict>
  <key>StartCalendarInterval</key>
  {times}
</dict>
</plist>
"#,
        id = xml(&job.id),
    )
}

pub fn cron_line(job: &Job, when: &When) -> String {
    let times = match *when {
        When::Hours { hours: 1 } => "0 * * * *".to_string(),
        When::Hours { hours } => format!("0 */{hours} * * *"),
        When::Day { hour, minute } => format!("{minute} {hour} * * *"),
        When::Week { day, hour, minute } => format!("{minute} {hour} * * {day}"),
    };
    // cron reads `%` as a line break before the shell ever sees it.
    let quote = |text: &str| format!("'{}'", text.replace('\'', r"'\''").replace('%', r"\%"));
    let env: String = job
        .env
        .iter()
        .map(|(key, value)| format!("{key}={} ", quote(value)))
        .collect();
    let words: Vec<String> = std::iter::once(job.program.display().to_string())
        .chain(job.args.iter().cloned())
        .map(|word| quote(&word))
        .collect();
    format!("{times} {env}{} # flowagent:{}", words.join(" "), job.id)
}

pub fn crontab_with(existing: &str, line: &str, id: &str) -> String {
    format!("{}{line}\n", crontab_without(existing, id))
}

pub fn crontab_without(existing: &str, id: &str) -> String {
    let mark = format!("# flowagent:{id}");
    existing
        .lines()
        .filter(|line| !line.trim_end().ends_with(&mark))
        .map(|line| format!("{line}\n"))
        .collect()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// One argument as Windows programs split their command line.
fn windows_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.into();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        // Backslashes only need doubling in front of a quote.
        let copies = if c == '"' { slashes * 2 + 1 } else { slashes };
        out.push_str(&"\\".repeat(copies));
        out.push(c);
        slashes = 0;
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}
