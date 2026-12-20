import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CalendarDays, Clock3, Globe2, Bell, Settings2, Plus, ArrowUpRight, Command } from "lucide-react";

type AppInfo = { name: string; version: string; platform: string };
type ClockEntry = { city: string; zone: string; label: string };

const initialClocks: ClockEntry[] = [
  { city: "Bengaluru", zone: "Asia/Kolkata", label: "You" },
  { city: "London", zone: "Europe/London", label: "Team" },
  { city: "New York", zone: "America/New_York", label: "Clients" },
];

function formatTime(zone: string) {
  return new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit", hour12: false, timeZone: zone }).format(new Date());
}
function formatDate(zone: string) {
  return new Intl.DateTimeFormat(undefined, { weekday: "short", day: "numeric", month: "short", timeZone: zone }).format(new Date());
}

export default function App() {
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 15_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    invoke<AppInfo>("app_info")
      .then(setAppInfo)
      .catch(() => setAppInfo({ name: "Chronos", version: "dev", platform: "browser preview" }));
  }, []);

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><Clock3 size={19} /></div>
          <span>chronos</span>
          <span className="brand-version">0.1</span>
        </div>
        <div className="nav-label">WORKSPACE</div>
        <nav className="navigation" aria-label="Main navigation">
          <button className="nav-item active"><Globe2 size={17} /> World clock</button>
          <button className="nav-item"><CalendarDays size={17} /> Agenda <span className="soon">Soon</span></button>
          <button className="nav-item"><Bell size={17} /> Reminders <span className="soon">Soon</span></button>
        </nav>
        <div className="sidebar-bottom">
          <button className="nav-item"><Settings2 size={17} /> Settings</button>
          <div className="local-first"><span className="status-dot" /><div><strong>Local-first</strong><small>Your data stays on this device</small></div></div>
        </div>
      </aside>

      <section className="content">
        <header className="topbar">
          <div className="breadcrumb">Workspace <span>/</span> World clock</div>
          <div className="top-actions">
            <span className="platform-label">{appInfo?.platform ?? "Desktop preview"}</span>
            <button className="icon-button" aria-label="Settings"><Settings2 size={17} /></button>
            <div className="avatar">C</div>
          </div>
        </header>

        <div className="page">
          <section className="page-heading">
            <div>
              <div className="eyebrow">YOUR GLOBAL DESK</div>
              <h1>World clock</h1>
              <p>Keep the important timezones close. Plan your day across the world.</p>
            </div>
            <button className="primary-button" disabled title="City search is part of the next implementation step"><Plus size={16} /> Add location</button>
          </section>

          <section className="hero-card">
            <div className="hero-copy">
              <div className="hero-kicker"><span className="live-dot" /> LOCAL TIME</div>
              <div className="hero-time">{new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit", hour12: false }).format(now)}</div>
              <div className="hero-date">{new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric", year: "numeric" }).format(now)}</div>
              <div className="hero-zone">Detected from your system timezone</div>
            </div>
            <div className="hero-decoration"><div className="orbit orbit-one" /><div className="orbit orbit-two" /><div className="orbit-core"><Globe2 size={34} /></div></div>
            <div className="hero-footer"><span>TIME, WITHOUT BORDERS</span><span><Command size={12} /> CHRONOS DESKTOP</span></div>
          </section>

          <section className="section-heading">
            <div><h2>Pinned locations</h2><p>Time at a glance, wherever work takes you.</p></div>
            <span className="count-label">03 LOCATIONS</span>
          </section>

          <section className="clock-grid">
            {initialClocks.map((clock, index) => (
              <article className="clock-card" key={clock.zone}>
                <div className="clock-card-top"><span className="clock-label">{clock.label}</span><span className="utc-label">{clock.zone}</span></div>
                <div className="city-name">{clock.city}</div>
                <div className="city-time">{formatTime(clock.zone)}</div>
                <div className="city-date">{formatDate(clock.zone)}</div>
                <div className="clock-card-bottom">
                  <span className="offset-label">UTC{new Intl.DateTimeFormat("en", { timeZone: clock.zone, timeZoneName: "shortOffset" }).formatToParts(now).find((part) => part.type === "timeZoneName")?.value.replace("GMT", "")}</span>
                  <span>{index === 0 ? "Local" : "World clock"}</span>
                </div>
              </article>
            ))}
          </section>

          <section className="next-step-card">
            <div className="next-icon"><CalendarDays size={19} /></div>
            <div className="next-copy"><strong>Your calendar, one glance away</strong><span>Connect Google, Microsoft or Apple Calendar to bring your meetings into Chronos.</span></div>
            <button className="text-button" disabled>Connect calendar <ArrowUpRight size={15} /></button>
          </section>

          <footer className="page-footer"><span>Built for people working across time.</span><span>{appInfo ? appInfo.name + " " + appInfo.version : "Chronos · local-first"}</span></footer>
        </div>
      </section>
    </main>
  );
}
