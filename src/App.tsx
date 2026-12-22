import { useEffect, useRef, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { getCurrentWindow } from "@tauri-apps/api/window"
import {
  AlertCircleIcon,
  CheckCircle2Icon,
  DownloadIcon,
  EraserIcon,
  LogInIcon,
  MinusIcon,
  XIcon,
  RefreshCwIcon,
  TerminalIcon,
} from "lucide-react"

import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"

type PatchResult = {
  ok: boolean
  message: string
}

type UpdateStatus = {
  supported: boolean
  current: string
  available: string | null
  notes: string
}

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
}

const tile = "rounded-[24px] p-4"

export function App() {
  const [logs, setLogs] = useState<string[]>([
    "Ready. Click Remove watermark when you want to hide the evaluation text.",
  ])
  const [running, setRunning] = useState(false)
  const [result, setResult] = useState<PatchResult | null>(null)
  const [startupEnabled, setStartupEnabled] = useState(false)
  const [startupBusy, setStartupBusy] = useState(false)
  const [update, setUpdate] = useState<UpdateStatus | null>(null)
  const [updating, setUpdating] = useState(false)
  const [updateError, setUpdateError] = useState<string | null>(null)
  const logRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const el = logRef.current
    if (el) {
      el.scrollTo({ top: el.scrollHeight, behavior: "smooth" })
    }
  }, [logs])

  useEffect(() => {
    if (!isTauri()) {
      return
    }

    let unlistenLog: (() => void) | undefined

    listen<string>("wwr-log", (event) => {
      setLogs((prev) => [...prev, event.payload])
    }).then((fn) => {
      unlistenLog = fn
    })

    invoke<boolean>("get_startup_enabled")
      .then(setStartupEnabled)
      .catch(() => setStartupEnabled(false))

    invoke<UpdateStatus>("check_for_update")
      .then(setUpdate)
      .catch(() => undefined)

    return () => {
      unlistenLog?.()
    }
  }, [])

  async function onRemove() {
    setRunning(true)
    setResult(null)
    setLogs(["Starting watermark removal…"])

    if (!isTauri()) {
      setLogs((prev) => [
        ...prev,
        "This preview cannot change Windows. Open the desktop app to remove the watermark.",
      ])
      setResult({
        ok: false,
        message: "Not running inside the Windows desktop app.",
      })
      setRunning(false)
      return
    }

    try {
      const next = await invoke<PatchResult>("remove_watermark")
      setResult(next)
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err)
      setLogs((prev) => [...prev, `ERROR: ${message}`])
      setResult({ ok: false, message })
    } finally {
      setRunning(false)
    }
  }

  async function onInstallUpdate() {
    setUpdating(true)
    setUpdateError(null)
    try {
      // On success the app restarts into the new version.
      await invoke("install_update")
    } catch (err) {
      setUpdateError(err instanceof Error ? err.message : String(err))
      setUpdating(false)
    }
  }

  async function onStartupChange(next: boolean) {
    if (!isTauri()) {
      setStartupEnabled(next)
      return
    }
    setStartupBusy(true)
    try {
      const enabled = await invoke<boolean>("set_startup_enabled", {
        enabled: next,
      })
      setStartupEnabled(enabled)
      setLogs((prev) => [
        ...prev,
        enabled
          ? "Sign-in reapply on. A silent copy was saved under your user folder and will run after you sign in."
          : "Sign-in reapply off. The silent copy and startup entry were removed.",
      ])
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err)
      setLogs((prev) => [...prev, `ERROR: ${message}`])
    } finally {
      setStartupBusy(false)
    }
  }

  function onWindow(action: "minimize" | "close") {
    if (!isTauri()) {
      return
    }
    const win = getCurrentWindow()
    void (action === "minimize" ? win.minimize() : win.close())
  }

  const status = running
    ? { title: "Working…", text: "Finding the watermark painter in Explorer." }
    : result?.ok
      ? { title: "Watermark removed", text: result.message }
      : result
        ? { title: "Something went wrong", text: result.message }
        : {
            title: "Ready",
            text: "Hides the corner “Evaluation copy” text on Insider builds. Does not activate Windows.",
          }

  return (
    <div className="flex h-svh flex-col gap-3 overflow-hidden bg-background p-4">
      {/* The window has no Windows frame: this header is its title bar. */}
      <header
        data-tauri-drag-region
        className="-mx-4 -mt-4 flex items-center gap-3 py-2 pr-2 pl-5 select-none"
      >
        <img
          src="/app-icon.png"
          alt=""
          className="pointer-events-none size-9 rounded-xl"
        />
        <h1
          data-tauri-drag-region
          className="min-w-0 flex-1 truncate text-base font-semibold tracking-tight"
        >
          Windows Insider Watermark Remover
        </h1>
        <span className="rounded-full bg-card px-3 py-1 text-xs font-medium text-muted-foreground">
          {update ? `v${update.current}` : "Portable"}
        </span>
        <div className="flex items-center gap-1">
          <button
            type="button"
            aria-label="Minimize"
            onClick={() => onWindow("minimize")}
            className="grid size-8 place-items-center rounded-[10px] text-muted-foreground outline-none hover:bg-card hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
          >
            <MinusIcon className="size-4" />
          </button>
          <button
            type="button"
            aria-label="Close"
            onClick={() => onWindow("close")}
            className="grid size-8 place-items-center rounded-[10px] text-muted-foreground outline-none hover:bg-[var(--k-pg)] hover:text-[var(--k-on-pg)] focus-visible:ring-3 focus-visible:ring-ring/50"
          >
            <XIcon className="size-4" />
          </button>
        </div>
      </header>

      <div className="grid shrink-0 grid-cols-[1.35fr_1fr] gap-3">
        {/* The stage: the one action this app is for. */}
        <section
          className={`${tile} row-span-2 flex flex-col justify-between gap-4 bg-[var(--k-stage)] text-[var(--k-on-stage)]`}
        >
          <div className="flex items-start gap-3">
            <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-[var(--k-stage-chip)]">
              {running ? (
                <Spinner />
              ) : result?.ok ? (
                <CheckCircle2Icon className="size-5" />
              ) : result ? (
                <AlertCircleIcon className="size-5" />
              ) : (
                <EraserIcon className="size-5" />
              )}
            </span>
            <div className="flex min-w-0 flex-col gap-1">
              <h2 className="text-lg leading-tight font-semibold">
                {status.title}
              </h2>
              <p className="line-clamp-3 text-sm text-[var(--k-on-stage-2)]">
                {status.text}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onRemove}
            disabled={running}
            className="inline-flex h-12 items-center justify-center gap-2 rounded-[20px] bg-[var(--k-act)] px-5 text-sm font-semibold text-[var(--k-on-act)] shadow-[0_12px_22px_-14px_var(--k-act)] transition-transform outline-none hover:brightness-105 focus-visible:ring-3 focus-visible:ring-[var(--k-act)]/50 active:scale-[.98] disabled:opacity-40"
          >
            {running ? <Spinner /> : <EraserIcon className="size-4" />}
            {running ? "Working…" : "Remove watermark"}
          </button>
        </section>

        {/* Sign-in tile */}
        <section
          onClick={(e) => {
            // The whole tile toggles; the switch handles its own clicks.
            if (
              startupBusy ||
              (e.target as HTMLElement).closest('[data-slot="switch"]')
            ) {
              return
            }
            void onStartupChange(!startupEnabled)
          }}
          className={`${tile} flex cursor-pointer items-start gap-3 bg-[var(--k-ps)] text-[var(--k-on-ps)]`}
        >
          <span className="grid size-9 shrink-0 place-items-center rounded-xl bg-[var(--k-on-ps)] text-[var(--k-ps)]">
            <LogInIcon className="size-4" />
          </span>
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <p id="startup-label" className="text-sm font-semibold">
              Remove after sign-in
            </p>
            <p className="text-xs opacity-80">
              Runs a silent copy after you sign in. It updates itself.
            </p>
          </div>
          <Switch
            aria-labelledby="startup-label"
            checked={startupEnabled}
            disabled={startupBusy}
            onCheckedChange={onStartupChange}
          />
        </section>

        {/* Update tile */}
        {update?.available ? (
          <section
            className={`${tile} flex items-start gap-3 bg-[var(--k-sf)] text-[var(--k-on-sf)]`}
          >
            <span className="grid size-9 shrink-0 place-items-center rounded-xl bg-[var(--k-on-sf)] text-[var(--k-sf)]">
              <DownloadIcon className="size-4" />
            </span>
            <div className="flex min-w-0 flex-1 flex-col gap-1.5">
              <p className="text-sm font-semibold">
                Version {update.available} is out
              </p>
              <p className="line-clamp-2 text-xs opacity-80">
                {updateError ??
                  "Downloaded from GitHub releases and checked before install."}
              </p>
              <button
                type="button"
                onClick={onInstallUpdate}
                disabled={updating}
                className="inline-flex h-8 w-fit items-center gap-1.5 rounded-full bg-[var(--k-on-sf)] px-3 text-xs font-semibold text-[var(--k-sf)] outline-none focus-visible:ring-3 focus-visible:ring-[var(--k-on-sf)]/40 disabled:opacity-40"
              >
                {updating ? (
                  <Spinner className="size-3.5" />
                ) : (
                  <DownloadIcon className="size-3.5" />
                )}
                {updating ? "Updating…" : "Update and restart"}
              </button>
            </div>
          </section>
        ) : (
          <section
            className={`${tile} flex items-start gap-3 bg-[var(--k-sk)] text-[var(--k-on-sk)]`}
          >
            <span className="grid size-9 shrink-0 place-items-center rounded-xl bg-[var(--k-on-sk)] text-[var(--k-sk)]">
              <RefreshCwIcon className="size-4" />
            </span>
            <div className="flex min-w-0 flex-col gap-0.5">
              <p className="text-sm font-semibold">
                {update ? "Up to date" : "Updates"}
              </p>
              <p className="text-xs opacity-80">
                Checks GitHub releases. No installer, no account.
              </p>
            </div>
          </section>
        )}
      </div>

      {/* Activity log: fills the rest of the window and scrolls on its own. */}
      <section
        className={`${tile} flex min-h-0 flex-1 flex-col gap-2 bg-[var(--k-log)] pb-2`}
      >
        <div className="flex items-center gap-2">
          <TerminalIcon className="size-4 text-muted-foreground" />
          <p className="flex-1 text-sm font-semibold">Activity log</p>
          <span className="rounded-full bg-muted px-2.5 py-0.5 text-xs text-muted-foreground">
            {logs.length} lines
          </span>
        </div>
        <div className="min-h-0 flex-1 overflow-hidden rounded-[14px] bg-muted">
          <div
            ref={logRef}
            className="h-full [scrollbar-width:thin] overflow-y-auto [mask-image:linear-gradient(to_bottom,transparent,black_18px)] px-3 py-2 font-mono text-xs leading-relaxed"
          >
            {logs.map((line, index) => (
              <div
                key={`${index}-${line.slice(0, 24)}`}
                className="text-foreground/90"
              >
                <span className="text-muted-foreground select-none">
                  {String(index + 1).padStart(3, "0")}
                </span>{" "}
                {line}
              </div>
            ))}
          </div>
        </div>
      </section>
    </div>
  )
}

export default App
