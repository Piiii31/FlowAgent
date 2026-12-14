//! What the window may ask for. Each command is a thin door onto `flow-app`,
//! where the work is done and tested.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use flow_app::apps::{
    about_apps, allow_apps, allow_sites, box_command, changed_apps, choose_flow,
    flow_apps as apps_of_flow, parse_ask, prepare_press, reply_line, run_press, safe_file_name,
    undo_changes, AppInfo, AppWindows, Apps, BoxTrial, BuildRequest, Builder, Built, Choice,
    FlowApp, Offer, Pending, Prepared, Press, PressSetup, Reply,
};
use flow_app::recovery::{self, Recovery};
use flow_app::{
    account, available_skills, changed_flow, claude_settings_file, claude_status, filled_connector,
    global_skills, inside, install_reviewed, keep_connector, list_folder, list_repo, make_folder,
    parse_connector, pin_skills, problems, project_skills, read_claude_servers, read_file,
    read_flow, readiness, review, set_token, stored_token, templates, web_hub, write_flow, Account,
    Api, Approved, Chat, ChatMessage, ChatUpdate, ClaudeStatus, CreateOptions, Draft, Entry,
    Favorite, Favorites, History, Keychain, Listing, NewSchedule, Pasted, Pick, PlanTurn, PlanView,
    Planner, Preview, Readiness, Review, RunRecord, Runs, Schedule, Schedules, Settings, Sink,
    StartRun, SystemScheduler, Trusted, When,
};
use flow_app::{choose_token, is_claude_link, is_github_link, publish_gist, Published, TOKEN_PAGE};
use flow_app::{find_python, Saver};
use flow_app::{find_skills, skill_steps, Need, Reader, Search};
use flow_app::{reading_choices, reading_model, ModelList, ReadingChoices};
use flow_core::{parse, to_markdown, Flow, McpServer};
use flow_runner::{describe, ClaudeCli, Description, Hooked};
use serde::{Deserialize, Serialize};
use skill_hub::{installed, remove, Installed, RepoHit};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// The event the window listens to for everything about a run.
const RUN_EVENT: &str = "run";
/// What Claude is doing while it plans a flow, one line at a time.
const CREATE_EVENT: &str = "create";
/// What happens in the conversation in the working folder, one update at a time.
const CHAT_EVENT: &str = "chat";
/// What Claude is doing while it builds an app, one line at a time.
const BUILD_EVENT: &str = "app-build";
/// An app pressed a button that runs a flow.
const BUTTON_EVENT: &str = "app-button";
/// The flow a button ran has ended.
const BUTTON_DONE_EVENT: &str = "app-button-done";
/// The window that pressed it has been closed.
const BUTTON_GONE_EVENT: &str = "app-button-gone";

pub struct App {
    pub models: ModelList,
    pub runs: Runs,
    pub planner: Planner,
    pub chat: Chat,
    pub apps: AppWindows,
    pub builder: Builder,
    /// The presses of app buttons that wait for a yes or an answer.
    pub presses: Mutex<Pending>,
    pub data: PathBuf,
}

fn pending(state: &App) -> MutexGuard<'_, Pending> {
    state.presses.lock().unwrap_or_else(PoisonError::into_inner)
}

type Answer<T> = Result<T, String>;

fn say(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The Claude Code to use. A window has no console to share, so each call must
/// not open one.
fn claude(data: &Path) -> Answer<ClaudeCli> {
    Ok(ClaudeCli {
        program: Settings::load(data).claude_program()?,
        hide_window: true,
    })
}

/// The model that reads skills: the one chosen in Settings, else the cheapest
/// Claude Code offers.
async fn skill_reader(data: &Path, models: &ModelList, claude: &ClaudeCli) -> String {
    let chosen = Settings::load(data)
        .reading_model
        .filter(|model| !model.is_empty());
    let list = match chosen {
        Some(_) => Vec::new(),
        None => models.of(claude).await,
    };
    reading_model(chosen.as_deref(), &list)
}

/// The token saver's hooks for a chat or a run, when the person turned it on.
async fn saver_hooked(state: &App, claude: &ClaudeCli) -> Option<Hooked> {
    if !Settings::load(&state.data).token_saver {
        return None;
    }
    let saver = Saver::new(&state.data);
    if !saver.ready() {
        return None;
    }
    saver.hooked(&skill_reader(&state.data, &state.models, claude).await)
}

/// Whether the token saver is downloaded and can run.
#[tauri::command]
pub fn saver_ready(state: State<'_, App>) -> bool {
    Saver::new(&state.data).ready()
}

/// Gets the token saver ready: it needs Python, and is downloaded once.
#[tauri::command]
pub async fn saver_prepare(state: State<'_, App>) -> Answer<()> {
    // It starts programs and waits, which must not hold up the window.
    let python = tauri::async_runtime::spawn_blocking(find_python)
        .await
        .map_err(say)?
        .ok_or("The token saver needs Python 3.10 or newer. Install it from python.org, then turn the saver on again.")?;
    Saver::new(&state.data)
        .install(&web_hub(), &python)
        .await
        .map_err(say)
}

/// Deletes the token saver and what it learned.
#[tauri::command]
pub fn saver_remove(state: State<'_, App>) -> Answer<()> {
    Saver::new(&state.data).remove().map_err(say)
}

/// Where agents work when no folder was chosen: a folder of their own, not the
/// home folder with everything in it.
#[tauri::command]
pub fn default_folder() -> Answer<String> {
    let folder = std::env::home_dir()
        .ok_or("this computer has no home folder")?
        .join("FlowAgent");
    std::fs::create_dir_all(&folder).map_err(say)?;
    Ok(folder.display().to_string())
}

#[tauri::command]
pub fn settings_get(state: State<'_, App>) -> Settings {
    Settings::load(&state.data)
}

#[tauri::command]
pub fn settings_save(state: State<'_, App>, settings: Settings) -> Answer<()> {
    settings.save(&state.data).map_err(say)
}

/// Asks Claude Code whether it is there and signed in. Costs nothing.
#[tauri::command]
pub async fn claude_check(state: State<'_, App>) -> Answer<ClaudeStatus> {
    let program = Settings::load(&state.data).claude_program().ok();
    // It starts a program and waits, which must not hold up the window.
    tauri::async_runtime::spawn_blocking(move || claude_status(program.as_deref()))
        .await
        .map_err(say)
}

#[tauri::command]
pub async fn reading_models(state: State<'_, App>) -> Answer<ReadingChoices> {
    let list = match claude(&state.data) {
        Ok(claude) => state.models.of(&claude).await,
        Err(_) => Vec::new(),
    };
    Ok(reading_choices(&list))
}

/// Reads skills on GitHub for the steps Claude asked about. Nothing is
/// installed: that waits for the person.
#[tauri::command]
pub async fn find_step_skills(
    state: State<'_, App>,
    flow: Flow,
    folder: String,
    needs: Vec<Need>,
    user_settings: bool,
) -> Answer<Search> {
    let claude = claude(&state.data)?;
    let folder = PathBuf::from(folder);
    let reader = Reader {
        model: skill_reader(&state.data, &state.models, &claude).await,
        engine: &claude,
        user_settings,
        workdir: &folder,
    };
    let steps = skill_steps(&flow.graph);
    Ok(find_skills(&web_hub(), &reader, &needs, &steps, &|_| {}).await)
}

#[tauri::command]
pub fn recovery_load(state: State<'_, App>) -> Option<Recovery> {
    recovery::load(&state.data)
}

#[tauri::command]
pub fn recovery_save(state: State<'_, App>, flow: Flow, path: Option<String>) -> Answer<()> {
    let saved_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let work = Recovery {
        flow,
        path,
        saved_at,
    };
    recovery::save(&state.data, &work).map_err(say)
}

#[tauri::command]
pub fn recovery_clear(state: State<'_, App>) -> Answer<()> {
    recovery::clear(&state.data).map_err(say)
}

/// A flow that comes with the app.
#[derive(Serialize)]
pub struct Example {
    id: &'static str,
    flow: Flow,
}

#[tauri::command]
pub fn examples() -> Vec<Example> {
    templates()
        .iter()
        .filter_map(|template| {
            Some(Example {
                id: template.id,
                flow: parse(template.text).ok()?,
            })
        })
        .collect()
}

#[tauri::command]
pub fn open_flow(path: String) -> Answer<Flow> {
    read_flow(&PathBuf::from(path))
}

#[tauri::command]
pub fn parse_flow(text: String) -> Answer<Flow> {
    parse(&text).map_err(say)
}

/// A flow about to leave the app, with where its skills come from written in.
#[derive(Serialize)]
pub struct Shared {
    flow: Flow,
    text: String,
    /// Skills that whoever receives the file cannot install from it.
    unknown_skills: Vec<String>,
}

fn share_ready(mut flow: Flow, folder: &str) -> Answer<Shared> {
    let unknown_skills = pin_skills(&mut flow, &PathBuf::from(folder));
    Ok(Shared {
        text: to_markdown(&flow).map_err(say)?,
        flow,
        unknown_skills,
    })
}

#[tauri::command]
pub fn flow_markdown(flow: Flow, folder: String) -> Answer<Shared> {
    share_ready(flow, &folder)
}

/// The flows the person starred, newest first.
#[tauri::command]
pub fn favorites_list(state: State<'_, App>) -> Vec<Favorite> {
    Favorites::new(&state.data).list()
}

/// Keeps the flow as a favorite, with where its skills come from written in.
#[tauri::command]
pub fn favorite_add(state: State<'_, App>, flow: Flow, folder: String) -> Answer<Favorite> {
    let shared = share_ready(flow, &folder)?;
    Favorites::new(&state.data).add(&shared.flow)
}

#[tauri::command]
pub fn favorite_open(state: State<'_, App>, id: String) -> Answer<Flow> {
    Favorites::new(&state.data).load(&id)
}

#[tauri::command]
pub fn favorite_remove(state: State<'_, App>, id: String) -> Answer<()> {
    Favorites::new(&state.data).remove(&id)
}

#[tauri::command]
pub fn save_flow(path: String, flow: Flow, folder: String) -> Answer<Shared> {
    let shared = share_ready(flow, &folder)?;
    write_flow(&PathBuf::from(path), &shared.flow)?;
    Ok(shared)
}

#[tauri::command]
pub fn check_flow(flow: Flow, folder: String) -> Vec<String> {
    problems(&flow, &PathBuf::from(folder))
}

#[tauri::command]
pub fn describe_flow(flow: Flow, folder: String) -> Description {
    describe(&flow, &PathBuf::from(folder))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    flow: Flow,
    folder: String,
    inputs: BTreeMap<String, String>,
    auto_approve: bool,
    user_settings: bool,
    #[serde(default)]
    source: Option<String>,
    /// An earlier run to keep the finished steps of.
    #[serde(default)]
    resume: Option<String>,
}

#[tauri::command]
pub async fn start_run(
    app: AppHandle,
    state: State<'_, App>,
    request: RunRequest,
) -> Answer<String> {
    let sink: Sink = Arc::new(move |update| {
        // A closed window is not a reason to stop the run.
        let _ = app.emit(RUN_EVENT, update);
    });
    let claude = claude(&state.data)?;
    let hooked = saver_hooked(&state, &claude).await;
    state.runs.start(
        StartRun {
            flow: request.flow,
            workdir: request.folder.into(),
            inputs: request.inputs,
            auto_approve: request.auto_approve,
            user_settings: request.user_settings,
            source: request.source,
            hooked,
            resume: request.resume,
            app_program: std::env::current_exe().ok(),
        },
        Arc::new(claude),
        &state.data,
        sink,
    )
}

#[tauri::command]
pub fn answer_checkpoint(
    state: State<'_, App>,
    run: String,
    node: String,
    answer: Option<String>,
) -> bool {
    state.runs.answer(&run, &node, answer)
}

#[tauri::command]
pub fn stop_run(state: State<'_, App>, run: String) -> bool {
    state.runs.stop(&run)
}

#[tauri::command]
pub fn history_list(state: State<'_, App>) -> Vec<RunRecord> {
    History::new(&state.data).list()
}

#[tauri::command]
pub fn history_load(state: State<'_, App>, id: String) -> Answer<RunRecord> {
    History::new(&state.data).load(&id).map_err(say)
}

/// Forgets these runs, and says how many.
#[tauri::command]
pub fn history_delete(state: State<'_, App>, ids: Vec<String>) -> Answer<usize> {
    History::new(&state.data).delete(&ids).map_err(say)
}

/// Gives a run a name and a note, in place of any it had.
#[tauri::command]
pub fn history_edit(
    state: State<'_, App>,
    id: String,
    title: Option<String>,
    note: Option<String>,
) -> Answer<RunRecord> {
    History::new(&state.data)
        .edit(&id, title, note)
        .map_err(say)
}

#[tauri::command]
pub fn history_clear(state: State<'_, App>) -> Answer<()> {
    History::new(&state.data).clear().map_err(say)
}

/// Writes a run's answer where the person says. The question is asked from here,
/// so the window never names the file.
#[tauri::command]
pub async fn save_answer(app: AppHandle, name: String, text: String) -> Answer<Option<String>> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Text", &["md", "txt"])
        .set_file_name(format!("{name}.md"))
        .blocking_save_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(say)?;
    std::fs::write(&path, text).map_err(say)?;
    Ok(Some(path.display().to_string()))
}

/// Shows the folder that holds settings, history and schedules. The window cannot
/// name any other.
#[tauri::command]
pub fn open_data_folder(app: AppHandle, state: State<'_, App>) -> Answer<()> {
    std::fs::create_dir_all(&state.data).map_err(say)?;
    app.opener()
        .open_path(state.data.display().to_string(), None::<&str>)
        .map_err(say)
}

#[derive(Serialize)]
pub struct ScheduleView {
    #[serde(flatten)]
    schedule: Schedule,
    when_text: String,
}

impl From<Schedule> for ScheduleView {
    fn from(schedule: Schedule) -> Self {
        ScheduleView {
            when_text: schedule.when.to_string(),
            schedule,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRequest {
    flow: Flow,
    folder: String,
    inputs: BTreeMap<String, String>,
    auto_approve: bool,
    user_settings: bool,
    when: When,
}

#[tauri::command]
pub fn schedule_list(state: State<'_, App>) -> Vec<ScheduleView> {
    let all = Schedules::new(&state.data).list();
    all.into_iter().map(ScheduleView::from).collect()
}

#[tauri::command]
pub async fn schedule_add(state: State<'_, App>, request: ScheduleRequest) -> Answer<ScheduleView> {
    // The app itself is what the system starts; see `scheduled_run` in main.
    let program = std::env::current_exe().map_err(say)?;
    let new = NewSchedule {
        flow_text: to_markdown(&request.flow).map_err(say)?,
        when: request.when,
        workdir: request.folder.into(),
        inputs: request.inputs,
        auto_approve: request.auto_approve,
        user_settings: request.user_settings,
        claude: claude(&state.data)
            .ok()
            .and_then(|claude| std::path::absolute(claude.program).ok()),
        app_program: Some(program.clone()),
    };
    Schedules::new(&state.data)
        .add(new, &program, &SystemScheduler)
        .map(ScheduleView::from)
        .map_err(say)
}

#[tauri::command]
pub async fn schedule_remove(state: State<'_, App>, id: String) -> Answer<()> {
    Schedules::new(&state.data)
        .remove(&id, &SystemScheduler)
        .map_err(say)
}

#[derive(Serialize)]
pub struct Found {
    repos: Vec<RepoHit>,
    /// Matching skills in Anthropic's own repository.
    official: Vec<String>,
}

#[tauri::command]
pub async fn search_skills(query: String) -> Answer<Found> {
    let hub = web_hub();
    let repos = hub.search(&query, 20).await.map_err(say)?;
    // Best effort: the search itself has already worked.
    let official = hub.official(&query).await.unwrap_or_default();
    Ok(Found { repos, official })
}

#[tauri::command]
pub async fn repo_skills(repo: String) -> Answer<Listing> {
    list_repo(&web_hub(), &repo).await
}

#[tauri::command]
pub async fn review_skills(
    repo: String,
    git_ref: Option<String>,
    paths: Vec<String>,
) -> Answer<Review> {
    review(&web_hub(), &repo, git_ref.as_deref(), &paths).await
}

/// Where a GitHub token comes from. The token itself never goes to the window.
#[derive(Serialize)]
pub struct TokenState {
    stored: bool,
    environment: bool,
}

// The keychain can be slow to answer, so these two stay off the window's thread.
#[tauri::command(async)]
pub fn github_token_state() -> TokenState {
    TokenState {
        stored: stored_token().is_some(),
        environment: std::env::var("GITHUB_TOKEN").is_ok_and(|token| !token.trim().is_empty()),
    }
}

/// Keeps the token in the system keychain; an empty one removes it.
#[tauri::command(async)]
pub fn save_github_token(token: Option<String>) -> Answer<()> {
    set_token(token.as_deref())
}

/// The token to use, from the environment or the keychain. It stays here.
fn github_token() -> Option<String> {
    choose_token(std::env::var("GITHUB_TOKEN").ok(), stored_token())
}

/// Whose token it is and what it may do, or `None` when there is no token.
#[tauri::command(async)]
pub fn github_account() -> Answer<Option<Account>> {
    match github_token() {
        Some(token) => account(&Api::default(), &token).map(Some),
        None => Ok(None),
    }
}

/// Puts the flow, as it is shared, in a Gist. The window asks only after the
/// person has read the text and pressed Publish.
#[tauri::command(async)]
pub fn github_publish(flow: Flow, folder: String, public: bool) -> Answer<Published> {
    let token = github_token().ok_or("Connect GitHub first: no token is saved.")?;
    let shared = share_ready(flow, &folder)?;
    let about = &shared.flow.meta.description;
    let description = match about.trim() {
        "" => format!("{}, a FlowAgent flow", shared.flow.meta.name),
        text => format!("{text} (a FlowAgent flow)"),
    };
    publish_gist(
        &Api::default(),
        &token,
        &shared.flow.meta.name,
        &shared.text,
        &description,
        public,
    )
}

/// Opens GitHub's page for making a token, with everything filled in.
#[tauri::command]
pub fn open_token_page(app: AppHandle) -> Answer<()> {
    app.opener().open_url(TOKEN_PAGE, None::<&str>).map_err(say)
}

/// Opens a page on GitHub, such as the Gist that was just made. Nothing else.
#[tauri::command]
pub fn open_github_link(app: AppHandle, url: String) -> Answer<()> {
    if !is_github_link(&url) {
        return Err("FlowAgent opens only pages on GitHub.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(say)
}

/// A project's skills folder, or the user's own.
fn skills_folder(project: Option<String>) -> Answer<PathBuf> {
    match project {
        Some(folder) => {
            let folder = PathBuf::from(folder);
            match folder.is_dir() {
                true => Ok(project_skills(&folder)),
                false => Err(format!("{} is not a folder", folder.display())),
            }
        }
        None => Ok(global_skills()),
    }
}

#[tauri::command]
pub async fn install_skills(
    repo: String,
    sha: String,
    paths: Vec<String>,
    project: Option<String>,
    allow_risky: bool,
) -> Answer<Vec<String>> {
    let target = skills_folder(project)?;
    install_reviewed(&web_hub(), &repo, &sha, &paths, &target, allow_risky).await
}

#[tauri::command]
pub fn installed_skills(project: Option<String>) -> Answer<Vec<Installed>> {
    installed(&skills_folder(project)?).map_err(say)
}

#[tauri::command]
pub fn remove_skill(name: String, project: Option<String>) -> Answer<()> {
    remove(&skills_folder(project)?, &name).map_err(say)
}

#[derive(Serialize)]
pub struct SkillChoice {
    name: String,
    about: String,
}

#[tauri::command]
pub fn skill_choices(folder: String) -> Vec<SkillChoice> {
    available_skills(&PathBuf::from(folder))
        .into_iter()
        .map(|(name, about)| SkillChoice { name, about })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequest {
    message: String,
    restart: bool,
    options: CreateOptions,
    folder: String,
    #[serde(default)]
    connectors: Vec<McpServer>,
}

/// Claude plans a flow, or changes its plan. Nothing is installed or run.
#[tauri::command]
pub async fn create_propose(
    app: AppHandle,
    state: State<'_, App>,
    request: CreateRequest,
) -> Answer<PlanView> {
    let folder = PathBuf::from(request.folder);
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let claude = claude(&state.data)?;
    let turn = PlanTurn {
        message: request.message,
        restart: request.restart,
        options: request.options,
        folder,
        about_connectors: about_apps(&state.data, &request.connectors),
        connectors: request.connectors,
        reading_model: skill_reader(&state.data, &state.models, &claude).await,
    };
    let progress = move |line: String| {
        // A closed window is not a reason to stop planning; Stop is.
        let _ = app.emit(CREATE_EVENT, line);
    };
    state
        .planner
        .turn(turn, &claude, &web_hub(), &progress)
        .await
        .map_err(say)
}

#[tauri::command]
pub fn create_cancel(state: State<'_, App>) -> bool {
    state.planner.stop()
}

/// Installs the ticked skills and hands over the planned flow.
#[tauri::command]
pub async fn create_approve(
    state: State<'_, App>,
    picks: Vec<Pick>,
    allow_risky: bool,
) -> Answer<Approved> {
    state.planner.approve(&web_hub(), &picks, allow_risky).await
}

/// Sends a message to Claude in the working folder. It returns when the turn is
/// over; what happens meanwhile arrives as events.
#[tauri::command]
pub async fn chat_send(app: AppHandle, state: State<'_, App>, message: ChatMessage) -> Answer<()> {
    let claude = claude(&state.data)?;
    let mut message = with_skills(message);
    message.hooked = saver_hooked(&state, &claude).await;
    state
        .chat
        .send(message, &claude, chat_events(app))
        .await
        .map_err(say)
}

/// Turns Remote Control on for the conversation. It returns when it is off
/// again; what happens meanwhile arrives as events.
#[tauri::command]
pub async fn chat_remote_on(
    app: AppHandle,
    state: State<'_, App>,
    message: ChatMessage,
) -> Answer<()> {
    let claude = claude(&state.data)?;
    let mut message = with_skills(message);
    message.hooked = saver_hooked(&state, &claude).await;
    state
        .chat
        .remote(message, &claude, chat_events(app))
        .await
        .map_err(say)
}

#[tauri::command]
pub fn chat_remote_off(state: State<'_, App>) -> bool {
    state.chat.remote_off()
}

/// The skills a changed flow may name are those in the folder it is about.
fn with_skills(mut message: ChatMessage) -> ChatMessage {
    if message.flow.is_some() {
        message.skills = available_skills(Path::new(&message.folder));
    }
    message
}

fn chat_events(app: AppHandle) -> impl FnMut(ChatUpdate) + Send {
    move |update| {
        // A closed window is not a reason to stop; Stop is.
        let _ = app.emit(CHAT_EVENT, update);
    }
}

/// The flow in a file Claude wrote in the chat, if it may replace the open one.
/// What the flow is allowed to do and may spend stay as the person set them.
#[tauri::command]
pub async fn flow_from_answer(
    file: String,
    base: Flow,
    folder: String,
    browser: bool,
) -> Answer<Flow> {
    let folder = PathBuf::from(folder);
    changed_flow(&file, &base, &folder, &available_skills(&folder), browser)
}

/// Opens a page on claude.ai, such as the one of a Remote Control session.
/// Nothing else.
#[tauri::command]
pub fn open_claude_link(app: AppHandle, url: String) -> Answer<()> {
    if !is_claude_link(&url) {
        return Err("FlowAgent opens only pages on claude.ai.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(say)
}

#[tauri::command]
pub fn chat_answer(state: State<'_, App>, id: String, allow: bool, always: bool) -> bool {
    state.chat.answer(&id, allow, always)
}

#[tauri::command]
pub fn chat_stop(state: State<'_, App>) -> bool {
    state.chat.stop()
}

#[tauri::command]
pub async fn folder_list(folder: String, path: String) -> Answer<Vec<Entry>> {
    list_folder(Path::new(&folder), &path).map_err(say)
}

#[tauri::command]
pub async fn folder_read(folder: String, path: String) -> Answer<Preview> {
    read_file(Path::new(&folder), &path).map_err(say)
}

/// Makes a folder to work in and says where it is.
#[tauri::command]
pub async fn folder_new(parent: String, name: String) -> Answer<String> {
    let made = make_folder(Path::new(&parent), &name).map_err(say)?;
    Ok(made.display().to_string())
}

/// Shows a file of the working folder in the system's file manager. Nothing is
/// opened or run.
#[tauri::command]
pub async fn folder_reveal(app: AppHandle, folder: String, path: String) -> Answer<()> {
    let folder = Path::new(&folder);
    inside(folder, &path).map_err(say)?;
    app.opener()
        .reveal_item_in_dir(folder.join(&path))
        .map_err(say)
}

/// Reads a connector the way people paste it. Its keys come back with it: they
/// are what the person has just typed.
#[tauri::command]
pub fn connector_read(text: String) -> Answer<Vec<Pasted>> {
    parse_connector(&text).map_err(say)
}

/// A connector Claude Code already has. The values of its keys stay here.
#[derive(Serialize)]
pub struct KnownConnector {
    name: String,
    config: serde_json::Value,
    /// The keys Claude Code holds for it, by name.
    copied: Vec<String>,
}

fn known_to_claude(folder: &str) -> Vec<Pasted> {
    claude_settings_file()
        .map(|file| read_claude_servers(&file, Path::new(folder)))
        .unwrap_or_default()
}

#[tauri::command(async)]
pub fn connectors_of_claude(folder: String) -> Vec<KnownConnector> {
    known_to_claude(&folder)
        .into_iter()
        .map(|found| KnownConnector {
            copied: found
                .secrets
                .into_iter()
                .map(|secret| secret.name)
                .collect(),
            name: found.name,
            config: found.config,
        })
        .collect()
}

/// Puts the keys of a connector that is being added into the system keychain.
/// Adding it is also the person's word that it may be started.
#[tauri::command(async)]
pub fn connector_keep(state: State<'_, App>, draft: Draft, folder: String) -> Answer<()> {
    keep_connector(&Keychain, &draft, &known_to_claude(&folder))?;
    Trusted::new(&state.data).add(&draft.config, Path::new(&folder))
}

/// Starts a connector through Claude Code to see whether it answers. Nothing is
/// sent to Claude, so it costs nothing.
#[tauri::command]
pub async fn connector_test(state: State<'_, App>, draft: Draft, folder: String) -> Answer<String> {
    Trusted::new(&state.data).add(&draft.config, Path::new(&folder))?;
    let config = filled_connector(&Keychain, &draft, &known_to_claude(&folder));
    claude(&state.data)?
        .check_server(&draft.name, &config, Path::new(&folder))
        .await
        .map_err(say)
}

#[derive(Serialize)]
pub struct ConnectorStatus {
    /// What Claude Code says, or `missing-key` or `unchecked`.
    status: String,
    /// The names of the keys that are nowhere to be found.
    missing: Vec<String>,
}

/// Whether a connector of the flow would answer. Its program is started only
/// when the person has approved it, or does so now with `approve`.
#[tauri::command]
pub async fn connector_status(
    state: State<'_, App>,
    name: String,
    config: serde_json::Value,
    folder: String,
    approve: bool,
) -> Answer<ConnectorStatus> {
    // One of the person's apps: FlowAgent answers for it, so there is nothing
    // to start, only the app to find.
    let connector = McpServer {
        name: name.clone(),
        config: config.clone(),
    };
    if let Some(id) = connector.app() {
        let there = Apps::new(&state.data)
            .find(id)
            .is_some_and(|app| app.has_data);
        return Ok(ConnectorStatus {
            status: if there { "connected" } else { "missing-app" }.into(),
            missing: Vec::new(),
        });
    }
    let folder = Path::new(&folder);
    let trusted = Trusted::new(&state.data);
    if approve {
        trusted.add(&config, folder)?;
    }
    let env = |name: &str| std::env::var(name).ok();
    let (status, missing) = match readiness(&Keychain, &trusted, &config, folder, env) {
        Readiness::MissingKey(missing) => ("missing-key".to_string(), missing),
        Readiness::Unchecked => ("unchecked".to_string(), Vec::new()),
        Readiness::Check(filled) => {
            let cli = claude(&state.data)?;
            let status = cli.check_server(&name, &filled, folder).await;
            (status.map_err(say)?, Vec::new())
        }
    };
    Ok(ConnectorStatus { status, missing })
}

/// The apps a flow's steps use, and what to ask before it runs.
#[tauri::command]
pub async fn flow_apps(
    state: State<'_, App>,
    flow: Flow,
    user_settings: bool,
) -> Answer<Vec<FlowApp>> {
    Ok(apps_of_flow(&state.data, &flow, user_settings))
}

/// The person said yes: this flow, as it reads now, may use these apps.
#[tauri::command]
pub async fn app_allow(state: State<'_, App>, flow: Flow, apps: Vec<String>) -> Answer<()> {
    allow_apps(&state.data, &flow, &apps)
}

/// The apps whose data a run changed and can be put back.
#[tauri::command]
pub async fn app_changes(state: State<'_, App>, run: String) -> Answer<Vec<AppInfo>> {
    Ok(changed_apps(&state.data, &run))
}

#[tauri::command]
pub async fn app_undo(state: State<'_, App>, run: String, id: String) -> Answer<()> {
    undo_changes(&state.data, &id, &run)
}

#[tauri::command]
pub fn apps_list(state: State<'_, App>) -> Vec<AppInfo> {
    Apps::new(&state.data).list()
}

#[derive(Clone, Serialize)]
struct Pressed {
    app: String,
    ask: u64,
    button: String,
    text: String,
}

#[derive(Clone, Serialize)]
struct PressDone {
    app: String,
    ask: u64,
    /// Why the flow gave no answer.
    error: Option<String>,
    /// Whether the app's window was still there to take it.
    delivered: bool,
}

#[derive(Clone, Serialize)]
struct PressGone {
    app: String,
    ask: u64,
}

/// Starts the app's window, or brings it forward, and listens for its presses.
fn show_app(app: &AppHandle, state: &App, program: &Path, id: &str) -> std::io::Result<()> {
    let (app, of) = (app.clone(), id.to_string());
    // What this window has asked, to drop when it is closed.
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (gone_app, gone_of, gone_asked) = (app.clone(), of.clone(), asked.clone());
    let left = move || {
        let asked = asked_by(&gone_asked).split_off(0);
        for ask in asked {
            if pending(&gone_app.state::<App>()).forget(&gone_of, ask) {
                let gone = PressGone {
                    app: gone_of.clone(),
                    ask,
                };
                let _ = gone_app.emit(BUTTON_GONE_EVENT, gone);
            }
        }
    };
    let heard = move |line: String| {
        let Some(ask) = parse_ask(&line) else { return };
        pending(&app.state::<App>()).asked(&of, ask.ask);
        asked_by(&asked).push(ask.ask);
        // The question is FlowAgent's own, so FlowAgent comes forward with it.
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            // A test leaves the focus where it is: taking it presses a key.
            if !crate::apps::switched_off("focus") {
                let _ = window.set_focus();
            }
        }
        let pressed = Pressed {
            app: of.clone(),
            ask: ask.ask,
            button: ask.button,
            text: ask.text,
        };
        let _ = app.emit(BUTTON_EVENT, pressed);
    };
    state
        .apps
        .open(id, || box_command(program, &state.data, id), heard, left)
        .map(drop)
}

fn asked_by(asked: &Mutex<Vec<u64>>) -> MutexGuard<'_, Vec<u64>> {
    asked.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Picks which flow a button of an app runs, on this computer.
#[tauri::command]
pub async fn app_button_choose(
    state: State<'_, App>,
    id: String,
    button: String,
    flow: Option<String>,
) -> Answer<()> {
    choose_flow(&state.data, &id, &button, flow.as_deref().map(Path::new))
}

/// What a press would do, to ask the person with. Nothing runs.
#[tauri::command]
pub async fn app_button_plan(
    state: State<'_, App>,
    id: String,
    ask: u64,
    button: String,
    text: String,
) -> Answer<Press> {
    let prepared = prepare_press(&state.data, &id, &button, &text)?;
    let press = prepared.press.clone();
    if !pending(&state).ready(&id, ask, prepared) {
        return Err("The app was closed.".into());
    }
    Ok(press)
}

/// The person said no, or there was nothing to ask: the app is told.
#[tauri::command]
pub fn app_button_decline(state: State<'_, App>, id: String, ask: u64, why: Option<String>) {
    let reply = why.map_or(Reply::Declined, Reply::Failed);
    if pending(&state).forget(&id, ask) {
        state.apps.answer(&id, &reply_line(ask, &reply));
    }
}

/// The person said yes: runs what was shown. Gives the run's id, to stop it by.
/// The answer goes to the app when the run ends.
#[tauri::command]
pub async fn app_button_run(
    app: AppHandle,
    state: State<'_, App>,
    id: String,
    ask: u64,
    folder: String,
) -> Answer<String> {
    let prepared = pending(&state).take(&id, ask);
    let started = start_press(&app, &state, prepared, &id, ask, folder).await;
    if let Err(why) = &started {
        let reply = reply_line(ask, &Reply::Failed(why.clone()));
        if pending(&state).forget(&id, ask) {
            state.apps.answer(&id, &reply);
        }
    }
    started
}

async fn start_press(
    app: &AppHandle,
    state: &App,
    prepared: Option<Prepared>,
    id: &str,
    ask: u64,
    folder: String,
) -> Answer<String> {
    let prepared = prepared.ok_or("That press is no longer waiting. Press the button again.")?;
    let claude = claude(&state.data)?;
    let setup = PressSetup {
        folder: folder.into(),
        hooked: saver_hooked(state, &claude).await,
        app_program: std::env::current_exe().ok(),
    };
    let (app, id) = (app.clone(), id.to_string());
    run_press(
        &state.runs,
        prepared,
        Arc::new(claude),
        &state.data,
        setup,
        move |answer| {
            let (reply, error) = match answer {
                Ok(text) => (Reply::Ran(text), None),
                Err(why) => (Reply::Failed(why.clone()), Some(why)),
            };
            let state = app.state::<App>();
            // Only the window that asked gets the answer, not one opened since.
            let delivered = pending(&state).forget(&id, ask)
                && state.apps.answer(&id, &reply_line(ask, &reply));
            let done = PressDone {
                app: id,
                ask,
                error,
                delivered,
            };
            let _ = app.emit(BUTTON_DONE_EVENT, done);
        },
    )
}

/// Shows one of the apps in its own window.
#[tauri::command]
pub async fn app_open(app: AppHandle, state: State<'_, App>, id: String) -> Answer<()> {
    crate::apps::supported()?;
    if !Apps::new(&state.data).list().iter().any(|app| app.id == id) {
        return Err("That is not one of your apps.".into());
    }
    let program = std::env::current_exe().map_err(say)?;
    show_app(&app, &state, &program, &id).map_err(|e| format!("could not open the app: {e}"))
}

/// Says yes to the sites an app lists, or takes the yes back. Only this window
/// can call it: an app's own window has no way to.
#[tauri::command]
pub async fn app_sites(state: State<'_, App>, id: String, allow: bool) -> Answer<()> {
    allow_sites(&state.data, &id, allow)
}

#[tauri::command]
pub async fn app_delete(state: State<'_, App>, id: String) -> Answer<()> {
    state.apps.close(&id);
    Apps::new(&state.data).delete(&id)
}

/// A window that shows the version before is opened again on the new one.
fn reopen(app: &AppHandle, state: &App, program: &Path, id: &str) {
    if state.apps.running(id) {
        state.apps.close(id);
        let _ = show_app(app, state, program, id);
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRequest {
    /// The app to change, or none for a new one.
    id: Option<String>,
    message: String,
    model: String,
    effort: String,
    budget_usd: f64,
    skills: Vec<String>,
    folder: String,
    user_settings: bool,
    /// The token of a received app to combine with the one changed.
    combine: Option<String>,
}

/// Claude makes a new app, or changes one. Only an app that passes its trial is
/// kept.
#[tauri::command]
pub async fn app_build(
    app: AppHandle,
    state: State<'_, App>,
    request: AppRequest,
) -> Answer<Built> {
    // Before anything is paid for: the trial at the end needs the box.
    crate::apps::supported()?;
    let claude = claude(&state.data)?;
    let program = std::env::current_exe().map_err(say)?;
    let request = BuildRequest {
        data: state.data.clone(),
        id: request.id,
        message: request.message,
        model: request.model,
        effort: request.effort,
        budget_usd: request.budget_usd,
        skills: request.skills,
        workdir: PathBuf::from(request.folder),
        instructions: Settings::load(&state.data).app_instructions,
        user_settings: request.user_settings,
        combine: request.combine,
    };
    let trial = BoxTrial {
        program: program.clone(),
    };
    let window = app.clone();
    let progress = move |line: String| {
        // A closed window is not a reason to stop building; Stop is.
        let _ = window.emit(BUILD_EVENT, line);
    };
    let built = state
        .builder
        .build(&request, &claude, &trial, &progress)
        .await
        .map_err(say)?;
    reopen(&app, &state, &program, &built.id);
    Ok(built)
}

#[tauri::command]
pub fn app_build_stop(state: State<'_, App>) -> bool {
    state.builder.stop()
}

/// Writes an app to a file the person picks, for someone else. Says where, or
/// nothing when they thought better of it.
#[tauri::command]
pub async fn app_share(
    app: AppHandle,
    state: State<'_, App>,
    id: String,
    include_data: bool,
) -> Answer<Option<String>> {
    let apps = Apps::new(&state.data);
    let found = apps.find(&id).ok_or("That is not one of your apps.")?;
    let picked = app
        .dialog()
        .file()
        .add_filter("FlowAgent app", &["flowapp"])
        .set_file_name(format!("{}.flowapp", safe_file_name(&found.name)))
        .blocking_save_file();
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(say)?;
    apps.share(&id, include_data, &path)?;
    Ok(Some(path.display().to_string()))
}

/// Says what an app file holds. Nothing of it is added or run yet.
#[tauri::command]
pub async fn app_receive(state: State<'_, App>, path: String) -> Answer<Offer> {
    let path = PathBuf::from(path);
    let ours = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("flowapp"));
    if !ours {
        return Err("FlowAgent adds apps from files that end in .flowapp.".into());
    }
    Apps::new(&state.data).review(&path)
}

#[tauri::command]
pub async fn app_receive_accept(
    app: AppHandle,
    state: State<'_, App>,
    token: String,
    choice: Choice,
) -> Answer<String> {
    let id = Apps::new(&state.data).accept(&token, choice)?;
    reopen(&app, &state, &std::env::current_exe().map_err(say)?, &id);
    Ok(id)
}

#[tauri::command]
pub fn app_receive_discard(state: State<'_, App>, token: String) {
    Apps::new(&state.data).discard(&token);
}

/// Puts an app back as it was before its last change.
#[tauri::command]
pub async fn app_go_back(app: AppHandle, state: State<'_, App>, id: String) -> Answer<u32> {
    let version = Apps::new(&state.data).go_back(&id)?;
    reopen(&app, &state, &std::env::current_exe().map_err(say)?, &id);
    Ok(version)
}
