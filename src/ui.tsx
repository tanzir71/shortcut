import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import { invoke } from "@tauri-apps/api/core"

export type Entry = {
  label: string
  keys?: string
  text?: string
  open?: string
}
export type Profile = {
  id: string
  name: string
  aka: string[]
  exe: string[]
  enabled: boolean
  shortcuts: Entry[]
}
export type MouseOptions = {
  enabled: boolean
  hotkey: string
  maps: Record<string, string[]>
}
export type Settings = {
  mouse: MouseOptions
  position: string
  click: boolean
  appName: boolean
  wait: number
  primary: boolean
  hideFull: boolean
  hotkey: string
  theme: string
}
export type Data = {
  startup: boolean
  apps: Profile[]
  settings: Settings
  defaults: string[]
}
export type Icons = Record<string, string | null>
export type Route = { page?: string; id?: string; row?: number; add?: Profile }
export const fail = (e: unknown) =>
  window.dispatchEvent(new CustomEvent("problem", { detail: String(e) }))
export function save(profile: Profile, reset = false) {
  return invoke("change_app", { profile, reset })
}
export function configure(settings: Settings) {
  return invoke("configure", { settings }).catch(fail)
}
export function files<T = string>(action: string) {
  return invoke<T | null>("files", { action })
}
const icons = import.meta.glob<string>("./assets/icons/*.svg", {
  query: "?url",
  import: "default",
  eager: true,
})
export function Icon({ name }: { name: string }) {
  return (
    <span
      aria-hidden="true"
      className="icon"
      style={{
        maskImage: "url(" + icons["./assets/icons/" + name + ".svg"] + ")",
      }}
    />
  )
}
export function Badge({ app, icons }: { app: Profile; icons?: Icons }) {
  const ref = useRef<HTMLCanvasElement>(null),
    src = icons?.[app.id]
  useEffect(() => {
    if (!ref.current || !src) return
    const pixels = Uint8ClampedArray.from(atob(src), (ch) => ch.charCodeAt(0))
    for (let i = 0; i < pixels.length; i += 4) {
      const [b, g, r, a] = pixels.subarray(i, i + 4)
      if (a) pixels.set([(r * 255) / a, (g * 255) / a, (b * 255) / a], i)
    }
    ref.current
      .getContext("2d")
      ?.putImageData(new ImageData(pixels, 32, 32), 0, 0)
  }, [src])
  return src ? (
    <canvas ref={ref} width={32} height={32} className="badge photo" />
  ) : (
    <span className="badge">
      {app.id === "windows-terminal" ? "T" : app.name[0]}
    </span>
  )
}
export function Toggle({
  label,
  value,
  change,
}: {
  label: string
  value: boolean
  change: (v: boolean) => void
}) {
  return (
    <button
      className="toggle"
      role="switch"
      aria-label={label}
      aria-checked={value}
      onClick={() => change(!value)}
    />
  )
}
export function Kbd({ keys }: { keys: string }) {
  return (
    <span className="keys">
      {keys.split(" ").map((s, i) => (
        <span key={i}>
          {i > 0 ? ", " : null}
          {s
            .split("+")
            .filter(Boolean)
            .map((k, j) => (
              <kbd key={j}>{k}</kbd>
            ))}
        </span>
      ))}
    </span>
  )
}
export function Choices({
  choices,
  value,
  change,
}: {
  choices: string[]
  value: string
  change: (s: string) => void
}) {
  return (
    <div className="choices">
      {choices.map((c) => (
        <button key={c} aria-pressed={value === c} onClick={() => change(c)}>
          {c}
        </button>
      ))}
    </div>
  )
}
export function Row({
  name,
  help,
  children,
}: {
  name: string
  help?: string
  children: ReactNode
}) {
  return (
    <div className="row">
      <div className="grow">
        {name}
        {help && <small>{help}</small>}
      </div>
      {children}
    </div>
  )
}
const names: Record<string, string> = {
  Escape: "Esc",
  " ": "Space",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
}
const symbols: Record<string, string> = {
  Comma: ",",
  Period: ".",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Minus: "-",
  Equal: "=",
  Backquote: "`",
}
export function recorded(e: KeyboardEvent) {
  if (
    e.repeat ||
    e.nativeEvent.isComposing ||
    [
      "Control",
      "Alt",
      "AltGraph",
      "Shift",
      "Meta",
      "Dead",
      "Unidentified",
    ].includes(e.key)
  )
    return
  const key =
    names[e.key] ||
    symbols[e.code] ||
    (/^(Key[A-Z]|Digit\d)$/.test(e.code) ? e.code.slice(-1) : e.key)
  return [
    e.metaKey && "Win",
    e.ctrlKey && "Ctrl",
    e.altKey && "Alt",
    e.shiftKey && "Shift",
    key,
  ]
    .filter(Boolean)
    .join("+")
}
export function Recorder({
  value,
  change,
  single = false,
}: {
  value: string
  change: (k: string) => void
  single?: boolean
}) {
  const [type, setType] = useState(false)
  const last = useRef(0)
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!type) ref.current?.focus()
  }, [type])
  return (
    <div
      className="recorder"
      ref={ref}
      tabIndex={type ? -1 : 0}
      onKeyDown={(e) => {
        if (type || e.target !== e.currentTarget) return
        e.preventDefault()
        const k = recorded(e)
        if (k) {
          change(
            !single && Date.now() - last.current < 1000 ? value + " " + k : k,
          )
          last.current = Date.now()
        }
      }}
    >
      {type ? (
        <input
          autoFocus
          className="grow"
          value={value}
          onChange={(e) => change(e.target.value)}
          placeholder="Ctrl+K Ctrl+S"
        />
      ) : (
        <>
          <Kbd keys={value} />
          <small>Press the new keys</small>
        </>
      )}
      <button
        title={type ? "Press keys" : "Type keys"}
        onClick={() => setType(!type)}
      >
        <Icon name={type ? "keyboard" : "type"} />
      </button>
    </div>
  )
}
export function ChangeKey({
  value,
  change,
}: {
  value: string
  change: (s: string) => void
}) {
  const [draft, set] = useState<string>()
  if (draft === undefined)
    return (
      <>
        <Kbd keys={value} />
        <button onClick={() => set(value)}>Change</button>
      </>
    )
  return (
    <div className="flex">
      <Recorder value={draft} change={set} single />
      <button onClick={() => set(undefined)}>Cancel</button>
      <button
        className="primary"
        onClick={() => {
          change(draft)
          set(undefined)
        }}
      >
        Save
      </button>
    </div>
  )
}
