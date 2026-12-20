import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  CalendarDays, Clock3, Globe2, Bell, Settings2, Plus, ArrowUpRight,
  Command, Search, X, MapPin,
} from "lucide-react";

type AppInfo = { name: string; version: string; platform: string };
type WorldClock = {
  id: number;
  timezoneId: string;
  cityLabel: string;
  customLabel: string | null;
  sortOrder: number;
};
type CityOption = { city: string; timezone: string; region: string };

const cityOptions: CityOption[] = [
  { city: "Bengaluru", timezone: "Asia/Kolkata", region: "India" },
  { city: "Mumbai", timezone: "Asia/Kolkata", region: "India" },
  { city: "Singapore", timezone: "Asia/Singapore", region: "Asia" },
  { city: "Tokyo", timezone: "Asia/Tokyo", region: "Asia" },
  { city: "Dubai", timezone: "Asia/Dubai", region: "Middle East" },
  { city: "London", timezone: "Europe/London", region: "Europe" },
  { city: "Berlin", timezone: "Europe/Berlin", region: "Europe" },
  { city: "Paris", timezone: "Europe/Paris", region: "Europe" },
  { city: "New York", timezone: "America/New_York", region: "North America" },
  { city: "Toronto", timezone: "America/Toronto", region: "North America" },
  { city: "San Francisco", timezone: "America/Los_Angeles", region: "North America" },
  { city: "Chicago", timezone: "America/Chicago", region: "North America" },
  { city: "Sydney", timezone: "Australia/Sydney", region: "Oceania" },
  { city: "Auckland", timezone: "Pacific/Auckland", region: "Oceania" },
];

function formatTime(zone: string, now: Date) {
  return new Intl.DateTimeFormat(undefined, {
    hour: "2-digit", minute: "2-digit", hour12: false, timeZone: zone,
  }).format(now);
}

function formatDate(zone: string, now: Date) {
  return new Intl.DateTimeFormat(undefined, {
    weekday: "short", day: "numeric", month: "short", timeZone: zone,
  }).format(now);
}

function formatOffset(zone: string, now: Date) {
  return new Intl.DateTimeFormat("en", {
    timeZone: zone, timeZoneName: "shortOffset",
  }).formatToParts(now).find((part) => part.type === "timeZoneName")?.value.replace("GMT", "UTC") ?? "";
}

export default function App() {
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [worldClocks, setWorldClocks] = useState<WorldClock[]>([]);
  const [now, setNow] = useState(() => new Date());
  const [isAdding, setIsAdding] = useState(false);
  const [search, setSearch] = useState("");
  const [error, setError] = useState("");

  async function loadClocks() {
    const clocks = await invoke<WorldClock[]>("list_world_clocks");
    setWorldClocks(clocks);
  }

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 15_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    invoke<AppInfo>("app_info").then(setAppInfo).catch(() => {
      setAppInfo({ name: "Chronos", version: "dev", platform: "browser preview" });
    });
    loadClocks().catch((reason: unknown) => {
      setError(reason instanceof Error ? reason.message : "Could not load saved world clocks.");
    });
  }, []);

  const filteredCities = useMemo(() => {
    const query = search.trim().toLowerCase();
    return cityOptions.filter((city) =>
      !query || city.city.toLowerCase().includes(query) ||
      city.timezone.toLowerCase().includes(query) ||
      city.region.toLowerCase().includes(query)
    );
  }, [search]);

  async function addClock(city: CityOption) {
    setError("");
    try {
      await invoke("add_world_clock", {
        cityLabel: city.city,
        timezoneId: city.timezone,
        customLabel: null,
      });
      await loadClocks();
      setIsAdding(false);
      setSearch("");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  async function removeClock(id: number) {
    setError("");
    try {
      await invoke("delete_world_clock", { id });
      await loadClocks();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><Clock3 size={19} /></div>
          <span>chronos</span><span className="brand-version">0.1</span>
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
            <button className="primary-button" onClick={() => { setError(""); setIsAdding(true); }}>
              <Plus size={16} /> Add location
            </button>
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
            <span className="count-label">{String(worldClocks.length).padStart(2, "0")} LOCATIONS</span>
          </section>

          {error && <div className="inline-error" role="alert">{error}</div>}

          {worldClocks.length > 0 ? (
            <section className="clock-grid">
              {worldClocks.map((clock) => (
                <article className="clock-card" key={clock.id}>
                  <div className="clock-card-top">
                    <span className="clock-label">{clock.customLabel || "World clock"}</span>
                    <button className="remove-clock" aria-label={"Remove " + clock.cityLabel} onClick={() => removeClock(clock.id)}><X size={14} /></button>
                  </div>
                  <div className="city-name">{clock.cityLabel}</div>
                  <div className="city-time">{formatTime(clock.timezoneId, now)}</div>
                  <div className="city-date">{formatDate(clock.timezoneId, now)}</div>
                  <div className="clock-card-bottom"><span className="offset-label">{formatOffset(clock.timezoneId, now)}</span><span>{clock.timezoneId}</span></div>
                </article>
              ))}
            </section>
          ) : (
            <section className="empty-clocks">
              <div className="empty-icon"><MapPin size={22} /></div>
              <strong>No locations pinned yet</strong>
              <span>Add cities to compare local times around the world.</span>
              <button className="text-button" onClick={() => setIsAdding(true)}>Add your first location <ArrowUpRight size={15} /></button>
            </section>
          )}

          <section className="next-step-card">
            <div className="next-icon"><CalendarDays size={19} /></div>
            <div className="next-copy"><strong>Your calendar, one glance away</strong><span>Connect Google, Microsoft or Apple Calendar to bring your meetings into Chronos.</span></div>
            <button className="text-button" disabled>Connect calendar <ArrowUpRight size={15} /></button>
          </section>

          <footer className="page-footer"><span>Built for people working across time.</span><span>{appInfo ? appInfo.name + " " + appInfo.version : "Chronos · local-first"}</span></footer>
        </div>
      </section>

      {isAdding && (
        <div className="modal-backdrop" role="presentation" onMouseDown={(event) => {
          if (event.target === event.currentTarget) setIsAdding(false);
        }}>
          <section className="city-modal" role="dialog" aria-modal="true" aria-labelledby="add-city-title">
            <div className="modal-heading">
              <div><div className="eyebrow">WORLD CLOCKS</div><h2 id="add-city-title">Add a location</h2></div>
              <button className="icon-button" aria-label="Close" onClick={() => setIsAdding(false)}><X size={17} /></button>
            </div>
            <label className="search-field"><Search size={16} /><input autoFocus value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search city or timezone…" /></label>
            <div className="city-results">
              {filteredCities.map((city) => (
                <button className="city-result" key={city.timezone} onClick={() => addClock(city)}>
                  <span className="city-result-icon"><Globe2 size={16} /></span>
                  <span className="city-result-name"><strong>{city.city}</strong><small>{city.region} · {city.timezone}</small></span>
                  <Plus size={16} />
                </button>
              ))}
              {filteredCities.length === 0 && <div className="no-results">No matching cities. Try a city name or timezone region.</div>}
            </div>
            <p className="modal-note">Locations are stored locally on this device.</p>
          </section>
        </div>
      )}
    </main>
  );
}
