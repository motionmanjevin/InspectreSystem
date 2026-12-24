"use client";

import { useEffect, useMemo, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";

type Track = {
  id: number;
  score: number;
  bbox: { x1: number; y1: number; x2: number; y2: number };
};

type Zone = {
  id: string;
  name: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
};

type LiveState = {
  camera: string;
  profile: string;
  detector: string;
  media_time: number;
  occupancy: number;
  tracks_reliable: boolean;
  motion: number;
  infer_ms: number;
  analyze_fps: number;
  tracks: Track[];
  zones: Zone[];
  heatmap: number[];
  heat_w: number;
  heat_h: number;
  qwen_ready: boolean;
  accelerator: string;
  note: string;
  source: string;
  stream_ok: boolean;
};

type Workflow = {
  id: string;
  title: string;
  detail: string;
  enabled: boolean;
};

type EventRecord = {
  id: string;
  kind: string;
  title: string;
  detail: string;
  media_time: number;
  occupancy: number;
  clip_status: string;
  review: string | null;
};

function clock(seconds: number) {
  const whole = Math.max(0, Math.floor(seconds));
  const m = Math.floor(whole / 60)
    .toString()
    .padStart(2, "0");
  const s = (whole % 60).toString().padStart(2, "0");
  return `${m}:${s}`;
}

export function Console() {
  const [state, setState] = useState<LiveState | null>(null);
  const [events, setEvents] = useState<EventRecord[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [question, setQuestion] = useState("What should the operator check in this window?");
  const [busy, setBusy] = useState<string | null>(null);
  const [frameTick, setFrameTick] = useState(0);
  const [workflows, setWorkflows] = useState<Workflow[]>([]);

  useEffect(() => {
    let alive = true;
    async function pull() {
      try {
        const [stateRes, eventRes, workflowRes] = await Promise.all([
          fetch("/engine/api/state", { cache: "no-store" }),
          fetch("/engine/api/events", { cache: "no-store" }),
          fetch("/engine/api/workflows", { cache: "no-store" }),
        ]);
        if (!stateRes.ok) throw new Error("The analysis engine is not responding.");
        const nextState = (await stateRes.json()) as LiveState;
        const nextEvents = eventRes.ok ? ((await eventRes.json()) as EventRecord[]) : [];
        const nextWorkflows = workflowRes.ok ? ((await workflowRes.json()) as Workflow[]) : [];
        if (!alive) return;
        setState(nextState);
        setEvents(nextEvents);
        setWorkflows(nextWorkflows);
        setSelected((current) => current ?? nextEvents[0]?.id ?? null);
        setError(null);
        setFrameTick((n) => n + 1);
      } catch (err) {
        if (!alive) return;
        setError(err instanceof Error ? err.message : "Engine unavailable");
      }
    }
    pull();
    const id = setInterval(pull, 700);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);

  const active = events.find((event) => event.id === selected) ?? events[0] ?? null;
  const heatMax = useMemo(
    () => Math.max(1, ...(state?.heatmap ?? [1])),
    [state?.heatmap],
  );

  async function requestClip(id: string) {
    setBusy(id);
    await fetch(`/engine/api/events/${id}/clip`, { method: "POST" });
    setBusy(null);
  }

  async function toggleWorkflow(id: string, enabled: boolean) {
    const res = await fetch(`/engine/api/workflows/${id}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ enabled }),
    });
    if (res.ok) setWorkflows((await res.json()) as Workflow[]);
  }

  async function review(id: string) {
    setBusy(id);
    const res = await fetch(`/engine/api/events/${id}/review`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ question }),
    });
    if (!res.ok) {
      setError(await res.text());
    }
    setBusy(null);
  }

  return (
    <main className="mx-auto flex w-full max-w-7xl flex-col gap-4 px-4 py-4 md:px-6">
      <header className="flex flex-col gap-3 border-b border-border pb-4 md:flex-row md:items-end md:justify-between">
        <div>
          <p className="text-xs tracking-[0.22em] text-muted-foreground uppercase">InSpectre</p>
          <h1 className="text-2xl font-semibold">Entrance watch</h1>
          <p className="max-w-2xl text-sm text-muted-foreground">
            Live analysis stays on this appliance. The recorder keeps the footage, and InSpectre asks it only for the window around an event.
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Badge variant="secondary">{state?.camera ?? "Entrance"}</Badge>
          <Badge variant="outline">{state?.profile ?? "starting"}</Badge>
          <Badge variant="outline">{state?.detector ?? "detector"}</Badge>
          <Badge variant={state?.stream_ok ? "secondary" : "outline"}>
            {state?.stream_ok ? "Stream live" : "Stream waiting"}
          </Badge>
        </div>
      </header>

      {error ? (
        <Card>
          <CardHeader>
            <CardTitle>Engine offline</CardTitle>
          </CardHeader>
          <CardContent className="text-sm text-muted-foreground">{error}</CardContent>
        </Card>
      ) : null}

      <section className="contents lg:grid lg:grid-cols-[minmax(0,1.6fr)_minmax(280px,0.8fr)] lg:items-start lg:gap-4">
        <Card className="order-1 overflow-hidden lg:order-1">
          <CardHeader className="flex flex-row items-center justify-between">
            <CardTitle>Live entrance</CardTitle>
            <span className="font-mono text-xs text-muted-foreground">
              {state ? clock(state.media_time) : "--:--"}
            </span>
          </CardHeader>
          <CardContent>
            <div className="relative overflow-hidden rounded-lg bg-black">
              {state ? (
                // The engine draws tracks onto the current frame. Footage is not stored here.
                // eslint-disable-next-line @next/next/no-img-element
                <img
                  src={`/engine/api/frame.jpg?t=${frameTick}`}
                  alt="Entrance camera with current person tracks"
                  className="h-auto w-full"
                />
              ) : (
                <div className="flex aspect-video items-center justify-center text-sm text-muted-foreground">
                  Waiting for the first analyzed frame.
                </div>
              )}
              {state?.zones.map((zone) => (
                <div
                  key={zone.id}
                  className="pointer-events-none absolute hidden border border-amber-300/70 md:block"
                  style={{
                    left: `${zone.x1 * 100}%`,
                    top: `${zone.y1 * 100}%`,
                    width: `${(zone.x2 - zone.x1) * 100}%`,
                    height: `${(zone.y2 - zone.y1) * 100}%`,
                  }}
                >
                  <span className="bg-black/60 px-1 text-[10px] text-amber-100">{zone.name}</span>
                </div>
              ))}
            </div>
            <div className="mt-3 flex flex-wrap gap-2 md:hidden">
              {(state?.zones ?? []).map((zone) => (
                <Badge key={zone.id} variant="outline">
                  {zone.name}
                </Badge>
              ))}
            </div>
            <dl className="mt-3 grid grid-cols-2 gap-2 text-sm md:grid-cols-4">
              <Stat label="People in view" value={state ? String(state.occupancy) : "—"} />
              <Stat label="Inference" value={state ? `${state.infer_ms.toFixed(0)} ms` : "—"} />
              <Stat label="Analyze rate" value={state ? `${state.analyze_fps} fps` : "—"} />
              <Stat
                label="Tracks"
                value={state ? (state.tracks_reliable ? "Stable" : "Crowd, treat as estimate") : "—"}
              />
            </dl>
            {state ? <p className="mt-2 text-xs text-muted-foreground">{state.note}</p> : null}
          </CardContent>
        </Card>

        <div className="order-4 flex flex-col gap-4 lg:order-2">
          <Card>
            <CardHeader>
              <CardTitle>Where people linger</CardTitle>
            </CardHeader>
            <CardContent>
              <div
                className="grid gap-px rounded-md bg-border p-px"
                style={{ gridTemplateColumns: `repeat(${state?.heat_w ?? 32}, minmax(0, 1fr))` }}
              >
                {(state?.heatmap ?? Array.from({ length: 32 * 18 }, () => 0)).map((value, index) => (
                  <div
                    key={index}
                    className="aspect-square"
                    style={{
                      background: `rgba(232, 168, 74, ${0.08 + (value / heatMax) * 0.85})`,
                    }}
                  />
                ))}
              </div>
              <p className="mt-2 text-xs text-muted-foreground">
                Heat is counted from track centers. It is not a recording.
              </p>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>Active rules</CardTitle>
            </CardHeader>
            <CardContent className="space-y-3">
              {workflows.length === 0 ? (
                <p className="text-sm text-muted-foreground">Workflow list is not available yet.</p>
              ) : (
                workflows.map((workflow) => (
                  <label key={workflow.id} className="flex items-start justify-between gap-3 text-sm">
                    <span>
                      <span className="block font-medium text-foreground">{workflow.title}</span>
                      <span className="text-muted-foreground">{workflow.detail}</span>
                    </span>
                    <Switch
                      checked={workflow.enabled}
                      onCheckedChange={(enabled) => toggleWorkflow(workflow.id, Boolean(enabled))}
                      aria-label={workflow.title}
                    />
                  </label>
                ))
              )}
            </CardContent>
          </Card>
        </div>
      </section>

      <section className="order-2 grid gap-4 lg:order-3 lg:grid-cols-[minmax(0,1fr)_minmax(280px,0.8fr)]">
        <Card className="order-2 lg:order-1">
          <CardHeader>
            <CardTitle>Events</CardTitle>
          </CardHeader>
          <CardContent>
            {events.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No events yet. Door crossings, counter dwell, and crowd buildup will land here.
              </p>
            ) : (
              <ScrollArea className="h-[28rem]">
                <div className="space-y-2 pr-3">
              {events.map((event) => (
                <button
                  key={event.id}
                  type="button"
                  onClick={() => setSelected(event.id)}
                  className={`w-full rounded-lg border px-3 py-2 text-left ${
                    active?.id === event.id ? "border-primary bg-muted" : "border-border"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-medium">{event.title}</span>
                    <span className="font-mono text-xs text-muted-foreground">
                      {clock(event.media_time)}
                    </span>
                  </div>
                  <p className="text-xs text-muted-foreground">{event.detail}</p>
                </button>
              ))}
                </div>
              </ScrollArea>
            )}
          </CardContent>
        </Card>

        <Card className="order-1 lg:order-2">
          <CardHeader>
            <CardTitle>Incident window</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {active ? (
              <>
                <p className="text-sm">{active.detail}</p>
                <p className="text-xs text-muted-foreground">
                  Clip status: {active.clip_status}. The sample NVR cuts about 10 seconds around the event.
                </p>
                <div className="flex flex-wrap gap-2">
                  <Button className="h-11 px-4" onClick={() => requestClip(active.id)} disabled={busy === active.id}>
                    Fetch NVR clip
                  </Button>
                  <Button
                    className="h-11 px-4"
                    variant="outline"
                    onClick={() => review(active.id)}
                    disabled={busy === active.id || !state?.qwen_ready}
                  >
                    Ask Qwen
                  </Button>
                </div>
                {!state?.qwen_ready ? (
                  <p className="text-xs text-muted-foreground">
                    Qwen review stays off until the appliance has a key. Local alerts still run.
                  </p>
                ) : null}
                <Textarea value={question} onChange={(event) => setQuestion(event.target.value)} />
                {active.clip_status === "ready" ? (
                  <video
                    className="w-full rounded-md bg-black"
                    controls
                    src={`/engine/api/events/${active.id}/clip.mp4`}
                  />
                ) : null}
                {active.review ? (
                  <div className="space-y-2 text-sm leading-6">
                    {plainNote(active.review).map((line, index) => (
                      <p key={index}>{line}</p>
                    ))}
                  </div>
                ) : (
                  <p className="text-xs text-muted-foreground">
                    No incident note yet. A review sends only this short window.
                  </p>
                )}
              </>
            ) : (
              <p className="text-sm text-muted-foreground">Select an event to pull its window from the recorder.</p>
            )}
          </CardContent>
        </Card>
      </section>
    </main>
  );
}

function plainNote(text: string) {
  return text
    .split("\n")
    .map((line) =>
      line
        .replace(/^#{1,6}\s*/, "")
        .replace(/\*\*/g, "")
        .replace(/^[-*]\s+/, "")
        .trim(),
    )
    .filter(Boolean);
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-md border border-border px-2 py-2">
      <dt className="text-[11px] text-muted-foreground">{label}</dt>
      <dd className="font-medium">{value}</dd>
    </div>
  );
}
