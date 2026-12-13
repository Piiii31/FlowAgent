import { useCallback, useEffect, useState } from "react";
import { api, type Schedule } from "../api";
import { CalendarClock } from "../ui/icons";
import { Waves } from "../ui/Waves";

export function Schedules() {
  const [schedules, setSchedules] = useState<Schedule[] | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(() => {
    api.scheduleList().then(setSchedules, (e) => setError(String(e)));
  }, []);
  useEffect(refresh, [refresh]);

  const remove = async (id: string) => {
    setAsking(null);
    setError(null);
    try {
      await api.scheduleRemove(id);
    } catch (e) {
      setError(String(e));
    }
    refresh();
  };

  return (
    <main className="screen">
      <h1 className="screen-title">Schedules</h1>
      <p className="page-lead">Flows that start on their own, at the times you chose.</p>
      {error && <p className="bad selectable mt-3">{error}</p>}
      {schedules?.length === 0 && (
        <div className="page-empty mt-4">
          <span className="badge badge-big" data-tone="rose" aria-hidden="true">
            <CalendarClock size={24} />
          </span>
          <h2>No schedules yet</h2>
          <p>Nothing runs on its own yet. Open a flow and choose Schedule.</p>
          <Waves />
        </div>
      )}
      <ul className="mt-3 grid gap-2">
        {schedules?.map((schedule) => (
          <li key={schedule.id} className="card">
            <div className="flex flex-wrap items-center gap-3">
              <strong>{schedule.flow}</strong>
              <span>{schedule.when_text}</span>
              {asking === schedule.id ? (
                <span className="ml-auto flex gap-1">
                  <button type="button" className="btn btn-small btn-danger" onClick={() => remove(schedule.id)}>
                    Remove it
                  </button>
                  <button type="button" className="btn btn-small" onClick={() => setAsking(null)}>
                    Keep it
                  </button>
                </span>
              ) : (
                <button type="button" className="btn btn-small btn-quiet ml-auto" onClick={() => setAsking(schedule.id)}>
                  Remove
                </button>
              )}
            </div>
            <p className="hint">
              Works in <span className="mono">{schedule.workdir}</span>
              {schedule.auto_approve && ". Approves its own pauses"}
            </p>
          </li>
        ))}
      </ul>
    </main>
  );
}
