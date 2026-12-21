import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CalendarDays, Clock3, Globe2, Bell, Settings2, Plus, ArrowUpRight, Command, Search, X, MapPin, ChevronUp, ChevronDown, Pencil, SlidersHorizontal } from "lucide-react";

type AppInfo = { name: string; version: string; platform: string };
type WorldClock = { id: number; timezoneId: string; cityLabel: string; customLabel: string | null; sortOrder: number };
type CityOption = { city: string; timezone: string; region: string };
type ProviderAccount = { id:string; provider:string; displayName:string; status:string; lastSyncedAt:string|null };
type CalendarSummary = { id:string; accountId:string; providerCalendarId:string; name:string; color:string|null; isPrimary:boolean; isSelected:boolean; syncStatus:string; lastSyncedAt:string|null };
const cityOptions: CityOption[] = [
  {city:"Bengaluru",timezone:"Asia/Kolkata",region:"India"},{city:"Mumbai",timezone:"Asia/Kolkata",region:"India"},{city:"Delhi",timezone:"Asia/Kolkata",region:"India"},
  {city:"Singapore",timezone:"Asia/Singapore",region:"Asia"},{city:"Tokyo",timezone:"Asia/Tokyo",region:"Asia"},{city:"Seoul",timezone:"Asia/Seoul",region:"Asia"},{city:"Dubai",timezone:"Asia/Dubai",region:"Middle East"},
  {city:"London",timezone:"Europe/London",region:"Europe"},{city:"Berlin",timezone:"Europe/Berlin",region:"Europe"},{city:"Paris",timezone:"Europe/Paris",region:"Europe"},{city:"Zurich",timezone:"Europe/Zurich",region:"Europe"},
  {city:"New York",timezone:"America/New_York",region:"North America"},{city:"Toronto",timezone:"America/Toronto",region:"North America"},{city:"San Francisco",timezone:"America/Los_Angeles",region:"North America"},{city:"Chicago",timezone:"America/Chicago",region:"North America"},
  {city:"Sydney",timezone:"Australia/Sydney",region:"Oceania"},{city:"Auckland",timezone:"Pacific/Auckland",region:"Oceania"},{city:"Honolulu",timezone:"Pacific/Honolulu",region:"Oceania"}
];
const pretty = (zone:string) => zone.split("/").pop()!.replace(/_/g," ");
function formatTime(zone:string, now:Date, hourFormat:string) {
  return new Intl.DateTimeFormat(undefined,{hour:"2-digit",minute:"2-digit",hour12:hourFormat==="12",timeZone:zone}).format(now);
}
function formatDate(zone:string, now:Date) {
  return new Intl.DateTimeFormat(undefined,{weekday:"short",day:"numeric",month:"short",timeZone:zone}).format(now);
}
function formatOffset(zone:string, now:Date) {
  return new Intl.DateTimeFormat("en",{timeZone:zone,timeZoneName:"shortOffset"}).formatToParts(now).find(p=>p.type==="timeZoneName")?.value.replace("GMT","UTC") ?? "";
}
export default function App() {
  const [appInfo,setAppInfo]=useState<AppInfo|null>(null);
  const [worldClocks,setWorldClocks]=useState<WorldClock[]>([]);
  const [timezones,setTimezones]=useState<string[]>([]);
  const [now,setNow]=useState(()=>new Date());
  const [isAdding,setIsAdding]=useState(false);
  const [search,setSearch]=useState("");
  const [error,setError]=useState("");
  const [hourFormat,setHourFormat]=useState("24");
  const [timeShift,setTimeShift]=useState(0);
  const [googleAccounts,setGoogleAccounts]=useState<ProviderAccount[]>([]);
  const [googleConnecting,setGoogleConnecting]=useState(false);
  const [googleClientId,setGoogleClientId]=useState("");
  const [googleBusy,setGoogleBusy]=useState(false);
  const [googleCalendars,setGoogleCalendars]=useState<Record<string,CalendarSummary[]>>({});
  const [expandedGoogleAccount,setExpandedGoogleAccount]=useState<string|null>(null);
  const [syncingCalendar,setSyncingCalendar]=useState<string|null>(null);
  const [microsoftAccounts,setMicrosoftAccounts]=useState<ProviderAccount[]>([]);
  const [microsoftConnecting,setMicrosoftConnecting]=useState(false);
  const [microsoftClientId,setMicrosoftClientId]=useState("");
  const [microsoftBusy,setMicrosoftBusy]=useState(false);
  const [microsoftCalendars,setMicrosoftCalendars]=useState<Record<string,CalendarSummary[]>>({});
  const [expandedMicrosoftAccount,setExpandedMicrosoftAccount]=useState<string|null>(null);
  const [appleAccounts,setAppleAccounts]=useState<ProviderAccount[]>([]);
  const [appleCalendars,setAppleCalendars]=useState<Record<string,CalendarSummary[]>>({});
  const [expandedAppleAccount,setExpandedAppleAccount]=useState<string|null>(null);
  const [appleBusy,setAppleBusy]=useState(false);
  async function loadClocks(){setWorldClocks(await invoke<WorldClock[]>("list_world_clocks"));}
  async function refresh(){await loadClocks();}
  useEffect(()=>{const timer=window.setInterval(()=>setNow(new Date()),15000);return()=>window.clearInterval(timer);},[]);
  useEffect(()=>{
    invoke<AppInfo>("app_info").then(info=>{setAppInfo(info);if(info.platform==="macos")invoke<ProviderAccount[]>("list_apple_accounts").then(setAppleAccounts).catch(()=>setAppleAccounts([]));}).catch(()=>setAppInfo({name:"Chronos",version:"dev",platform:"browser preview"}));
    invoke<string[]>("timezone_catalog").then(setTimezones).catch(()=>setTimezones([]));
    invoke<string>("clock_hour_format").then(setHourFormat).catch(()=>undefined);
    loadClocks().catch((reason:unknown)=>setError(String(reason)));
    invoke<ProviderAccount[]>("list_google_accounts").then(setGoogleAccounts).catch(()=>setGoogleAccounts([]));
    invoke<ProviderAccount[]>("list_microsoft_accounts").then(setMicrosoftAccounts).catch(()=>setMicrosoftAccounts([]));
  },[]);
  const shiftedNow=useMemo(()=>new Date(now.getTime()+timeShift*3600000),[now,timeShift]);
  const filteredCities=useMemo(()=>{
    const q=search.trim().toLowerCase();
    const aliases=cityOptions.filter(city=>!q||city.city.toLowerCase().includes(q)||city.timezone.toLowerCase().includes(q)||city.region.toLowerCase().includes(q));
    const aliasZones=new Set(aliases.map(c=>c.timezone));
    const exactZones=timezones.filter(zone=>!aliasZones.has(zone)&&(!q||zone.toLowerCase().includes(q)||pretty(zone).toLowerCase().includes(q))).slice(0,80)
      .map(zone=>({city:pretty(zone),timezone:zone,region:zone.split("/")[0].replace(/_/g," ")}));
    return [...aliases,...exactZones].slice(0,100);
  },[search,timezones]);
  async function addClock(city:CityOption){
    setError("");
    try{await invoke("add_world_clock",{cityLabel:city.city,timezoneId:city.timezone,customLabel:null});await refresh();setIsAdding(false);setSearch("");}
    catch(reason){setError(String(reason));}
  }
  async function removeClock(id:number){try{await invoke("delete_world_clock",{id});await refresh();}catch(reason){setError(String(reason));}}
  async function editLabel(clock:WorldClock){
    const value=window.prompt("Label this clock",clock.customLabel??"");
    if(value===null)return;
    try{await invoke("update_world_clock",{id:clock.id,customLabel:value.trim()||null});await refresh();}catch(reason){setError(String(reason));}
  }
  async function moveClock(index:number,direction:-1|1){
    const next=[...worldClocks];const target=index+direction;if(target<0||target>=next.length)return;
    [next[index],next[target]]=[next[target],next[index]];
    setWorldClocks(next);
    try{await invoke("reorder_world_clocks",{ids:next.map(clock=>clock.id)});await refresh();}
    catch(reason){setError(String(reason));await refresh();}
  }
  async function disconnectGoogle(accountId:string){
    if(!window.confirm("Disconnect this Google account and remove its locally cached calendars and events?"))return;
    try{await invoke("disconnect_google_account",{accountId});setGoogleAccounts(current=>current.filter(item=>item.id!==accountId));setGoogleCalendars(current=>{const next={...current};delete next[accountId];return next;});if(expandedGoogleAccount===accountId)setExpandedGoogleAccount(null);}
    catch(reason){setError(String(reason));}
  }
  async function loadGoogleCalendars(accountId:string){
    setError("");
    try{const calendars=await invoke<CalendarSummary[]>("list_google_calendars",{accountId});setGoogleCalendars(current=>({...current,[accountId]:calendars}));setExpandedGoogleAccount(accountId);}
    catch(reason){setError(String(reason));}
  }
  async function selectGoogleCalendar(accountId:string,calendarId:string,selected:boolean){
    try{await invoke("set_google_calendar_selected",{accountId,calendarId,selected});setGoogleCalendars(current=>({...current,[accountId]:(current[accountId]||[]).map(item=>item.id===calendarId?{...item,isSelected:selected}:item)}));}
    catch(reason){setError(String(reason));}
  }
  async function syncGoogleCalendar(accountId:string,calendarId:string){
    setSyncingCalendar(calendarId);setError("");
    try{await invoke("sync_google_calendar",{accountId,calendarId});await loadGoogleCalendars(accountId);}
    catch(reason){setError(String(reason));}
    finally{setSyncingCalendar(null);}
  }
  async function connectGoogle(){
    setGoogleBusy(true);setError("");
    try{const account=await invoke<ProviderAccount>("connect_google_account",{clientId:googleClientId.trim()});setGoogleAccounts(current=>[...current.filter(item=>item.id!==account.id),account]);setGoogleConnecting(false);setGoogleClientId("");}
    catch(reason){setError(String(reason));}
    finally{setGoogleBusy(false);}
  }
  async function disconnectMicrosoft(accountId:string){
    if(!window.confirm("Disconnect this Microsoft account and remove its locally cached calendars and events?"))return;
    try{await invoke("disconnect_microsoft_account",{accountId});setMicrosoftAccounts(current=>current.filter(item=>item.id!==accountId));setMicrosoftCalendars(current=>{const next={...current};delete next[accountId];return next;});if(expandedMicrosoftAccount===accountId)setExpandedMicrosoftAccount(null);}
    catch(reason){setError(String(reason));}
  }
  async function loadMicrosoftCalendars(accountId:string){
    setError("");
    try{const calendars=await invoke<CalendarSummary[]>("list_microsoft_calendars",{accountId});setMicrosoftCalendars(current=>({...current,[accountId]:calendars}));setExpandedMicrosoftAccount(accountId);}
    catch(reason){setError(String(reason));}
  }
  async function selectMicrosoftCalendar(accountId:string,calendarId:string,selected:boolean){
    try{await invoke("set_microsoft_calendar_selected",{accountId,calendarId,selected});setMicrosoftCalendars(current=>({...current,[accountId]:(current[accountId]||[]).map(item=>item.id===calendarId?{...item,isSelected:selected}:item)}));}
    catch(reason){setError(String(reason));}
  }
  async function syncMicrosoftCalendar(accountId:string,calendarId:string){
    setSyncingCalendar("microsoft:"+calendarId);setError("");
    try{await invoke("sync_microsoft_calendar",{accountId,calendarId});await loadMicrosoftCalendars(accountId);}
    catch(reason){setError(String(reason));}
    finally{setSyncingCalendar(null);}
  }
  async function connectMicrosoft(){
    setMicrosoftBusy(true);setError("");
    try{const account=await invoke<ProviderAccount>("connect_microsoft_account",{clientId:microsoftClientId.trim()});setMicrosoftAccounts(current=>[...current.filter(item=>item.id!==account.id),account]);setMicrosoftConnecting(false);setMicrosoftClientId("");}
    catch(reason){setError(String(reason));}
    finally{setMicrosoftBusy(false);}
  }
  async function connectApple(){
    setAppleBusy(true);setError("");
    try{const account=await invoke<ProviderAccount>("connect_apple_account");setAppleAccounts(current=>[...current.filter(item=>item.id!==account.id),account]);await loadAppleCalendars(account.id);}
    catch(reason){setError(String(reason));}
    finally{setAppleBusy(false);}
  }
  async function loadAppleCalendars(accountId:string){
    setError("");
    try{const calendars=await invoke<CalendarSummary[]>("list_apple_calendars",{accountId});setAppleCalendars(current=>({...current,[accountId]:calendars}));setExpandedAppleAccount(accountId);}
    catch(reason){setError(String(reason));}
  }
  async function selectAppleCalendar(accountId:string,calendarId:string,selected:boolean){
    try{await invoke("set_apple_calendar_selected",{accountId,calendarId,selected});setAppleCalendars(current=>({...current,[accountId]:(current[accountId]||[]).map(item=>item.id===calendarId?{...item,isSelected:selected}:item)}));}
    catch(reason){setError(String(reason));}
  }
  async function syncAppleCalendar(accountId:string,calendarId:string){
    setSyncingCalendar("apple:"+calendarId);setError("");
    try{await invoke("sync_apple_calendar",{accountId,calendarId});await loadAppleCalendars(accountId);}
    catch(reason){setError(String(reason));}
    finally{setSyncingCalendar(null);}
  }
  async function disconnectApple(accountId:string){
    if(!window.confirm("Disconnect Apple Calendar from Chronos and remove its local cache? Your macOS calendars and events will not be changed."))return;
    try{await invoke("disconnect_apple_account",{accountId});setAppleAccounts(current=>current.filter(item=>item.id!==accountId));setAppleCalendars(current=>{const next={...current};delete next[accountId];return next;});if(expandedAppleAccount===accountId)setExpandedAppleAccount(null);}
    catch(reason){setError(String(reason));}
  }
  useEffect(()=>{
    if(appInfo?.platform!=="macos"||appleAccounts.length===0)return;
    const refreshSelected=async()=>{
      for(const account of appleAccounts){
        try{
          const calendars=await invoke<CalendarSummary[]>("list_apple_calendars",{accountId:account.id});
          setAppleCalendars(current=>({...current,[account.id]:calendars}));
          for(const calendar of calendars.filter(item=>item.isSelected)){
            await invoke("sync_apple_calendar",{accountId:account.id,calendarId:calendar.id});
          }
        }catch(reason){setError(String(reason));}
      }
    };
    const onFocus=()=>{void refreshSelected();};
    window.addEventListener("focus",onFocus);
    const timer=window.setInterval(()=>{void refreshSelected();},300000);
    return()=>{window.clearInterval(timer);window.removeEventListener("focus",onFocus);};
  },[appInfo?.platform,appleAccounts]);
  async function changeHourFormat(value:string){
    setHourFormat(value);
    try{await invoke("set_clock_hour_format",{format:value});}catch(reason){setError(String(reason));}
  }
  return <main className="app-shell">
    <aside className="sidebar"><div className="brand"><div className="brand-mark"><Clock3 size={19}/></div><span>chronos</span><span className="brand-version">0.2</span></div>
      <div className="nav-label">WORKSPACE</div><nav className="navigation" aria-label="Main navigation"><button className="nav-item active"><Globe2 size={17}/> World clock</button><button className="nav-item"><CalendarDays size={17}/> Agenda <span className="soon">Soon</span></button><button className="nav-item"><Bell size={17}/> Reminders <span className="soon">Soon</span></button></nav>
      <div className="sidebar-bottom"><button className="nav-item"><Settings2 size={17}/> Settings</button><div className="local-first"><span className="status-dot"/><div><strong>Local-first</strong><small>Works without an internet connection</small></div></div></div>
    </aside>
    <section className="content"><header className="topbar"><div className="breadcrumb">Workspace <span>/</span> World clock</div><div className="top-actions"><span className="platform-label">{appInfo?.platform??"Desktop preview"}</span><button className="icon-button" aria-label="Settings"><Settings2 size={17}/></button><div className="avatar">C</div></div></header>
      <div className="page">
        <section className="page-heading"><div><div className="eyebrow">YOUR GLOBAL DESK</div><h1>World clock</h1><p>Keep the important timezones close. Plan your day across the world.</p></div><button className="primary-button" onClick={()=>{setError("");setIsAdding(true);}}><Plus size={16}/> Add location</button></section>
        <section className="hero-card"><div className="hero-copy"><div className="hero-kicker"><span className="live-dot"/> LOCAL TIME</div><div className="hero-time">{formatTime(Intl.DateTimeFormat().resolvedOptions().timeZone,now,hourFormat)}</div><div className="hero-date">{new Intl.DateTimeFormat(undefined,{weekday:"long",month:"long",day:"numeric",year:"numeric"}).format(now)}</div><div className="hero-zone">Your device timezone · {Intl.DateTimeFormat().resolvedOptions().timeZone}</div></div><div className="hero-decoration"><div className="orbit orbit-one"/><div className="orbit orbit-two"/><div className="orbit-core"><Globe2 size={34}/></div></div><div className="hero-footer"><span>TIME, WITHOUT BORDERS</span><span><Command size={12}/> CHRONOS DESKTOP</span></div></section>
        <section className="section-heading"><div><h2>Pinned locations</h2><p>Time at a glance, wherever work takes you.</p></div><div className="clock-tools"><label className="format-picker"> <span>TIME</span><select aria-label="Hour format" value={hourFormat} onChange={e=>changeHourFormat(e.target.value)}><option value="24">24-hour</option><option value="12">12-hour</option></select></label><span className="count-label">{String(worldClocks.length).padStart(2,"0")} LOCATIONS</span></div></section>
        {error&&<div className="inline-error" role="alert">{error}</div>}
        {worldClocks.length>0?<section className="clock-grid">{worldClocks.map((clock,index)=><article className="clock-card" key={clock.id}>
          <div className="clock-card-top"><button className="clock-label label-edit" title="Edit label" onClick={()=>editLabel(clock)}>{clock.customLabel||"Add label"} <Pencil size={11}/></button><div className="clock-controls"><button className="remove-clock" aria-label="Move up" disabled={index===0} onClick={()=>moveClock(index,-1)}><ChevronUp size={14}/></button><button className="remove-clock" aria-label="Move down" disabled={index===worldClocks.length-1} onClick={()=>moveClock(index,1)}><ChevronDown size={14}/></button><button className="remove-clock" aria-label={"Remove "+clock.cityLabel} onClick={()=>removeClock(clock.id)}><X size={14}/></button></div></div>
          <div className="city-name">{clock.cityLabel}</div><div className="city-time">{formatTime(clock.timezoneId,shiftedNow,hourFormat)}</div><div className="city-date">{formatDate(clock.timezoneId,shiftedNow)}</div><div className="clock-card-bottom"><span className="offset-label">{formatOffset(clock.timezoneId,shiftedNow)}</span><span>{clock.timezoneId}</span></div>
        </article>)}</section>:<section className="empty-clocks"><div className="empty-icon"><MapPin size={22}/></div><strong>No locations pinned yet</strong><span>Add cities to compare local times around the world.</span><button className="text-button" onClick={()=>setIsAdding(true)}>Add your first location <ArrowUpRight size={15}/></button></section>}
        <section className="comparison-card"><div className="comparison-title"><div className="next-icon"><SlidersHorizontal size={18}/></div><div className="next-copy"><strong>Time comparison</strong><span>Move the timeline to compare another moment across every pinned city.</span></div><strong className="shift-value">{timeShift===0?"Now":timeShift>0?"+"+timeShift+"h":timeShift+"h"}</strong></div><input aria-label="Time comparison offset" type="range" min="-12" max="12" step="1" value={timeShift} onChange={e=>setTimeShift(Number(e.target.value))}/><div className="range-labels"><span>12 hours earlier</span><button onClick={()=>setTimeShift(0)}>Reset to now</button><span>12 hours later</span></div></section>
        <section className="next-step-card"><div className="next-icon"><CalendarDays size={19}/></div><div className="next-copy"><strong>Bring your calendar into Chronos</strong><span>Connect Google or Microsoft, or use Apple Calendar directly on macOS. Calendar access is read-only; sync state stays on this device.</span></div><div className="calendar-connect-actions"><button className="text-button" onClick={()=>{setError("");setGoogleConnecting(true);}}>Connect Google <ArrowUpRight size={15}/></button><button className="text-button" onClick={()=>{setError("");setMicrosoftConnecting(true);}}>Connect Microsoft <ArrowUpRight size={15}/></button>{appInfo?.platform==="macos"&&<button className="text-button" disabled={appleBusy} onClick={connectApple}>{appleBusy?"Requesting access…":"Enable Apple Calendar"} <ArrowUpRight size={15}/></button>}</div></section>
        {googleAccounts.length>0&&<section className="connected-accounts"><div className="connected-heading">CONNECTED GOOGLE ACCOUNTS</div>{googleAccounts.map(account=><div className="google-account-block" key={account.id}><div className="connected-account"><span className="connected-dot"/><div><strong>{account.displayName}</strong><small>Google Calendar · {account.status}</small></div><div className="google-account-actions"><button className="text-button" onClick={()=>expandedGoogleAccount===account.id?setExpandedGoogleAccount(null):loadGoogleCalendars(account.id)}>{expandedGoogleAccount===account.id?"Hide calendars":"Manage calendars"}</button><button className="text-button disconnect-google" onClick={()=>disconnectGoogle(account.id)}>Disconnect</button></div></div>{expandedGoogleAccount===account.id&&<div className="google-calendar-list">{(googleCalendars[account.id]||[]).map(calendar=><div className="google-calendar-row" key={calendar.id}><label><input type="checkbox" checked={calendar.isSelected} onChange={event=>selectGoogleCalendar(account.id,calendar.id,event.target.checked)}/><span className="google-calendar-name">{calendar.name}{calendar.isPrimary&&<small>Primary</small>}</span></label><div className="google-calendar-actions"><span>{calendar.syncStatus==="synced"?"Synced":calendar.syncStatus}</span><button className="text-button" disabled={!calendar.isSelected||syncingCalendar===calendar.id} onClick={()=>syncGoogleCalendar(account.id,calendar.id)}>{syncingCalendar===calendar.id?"Syncing…":"Sync now"}</button></div></div>)}</div>}</div>)}</section>}
        {microsoftAccounts.length>0&&<section className="connected-accounts"><div className="connected-heading">CONNECTED MICROSOFT ACCOUNTS</div>{microsoftAccounts.map(account=><div className="google-account-block" key={account.id}><div className="connected-account"><span className="connected-dot"/><div><strong>{account.displayName}</strong><small>Microsoft Outlook · {account.status}</small></div><div className="google-account-actions"><button className="text-button" onClick={()=>expandedMicrosoftAccount===account.id?setExpandedMicrosoftAccount(null):loadMicrosoftCalendars(account.id)}>{expandedMicrosoftAccount===account.id?"Hide calendars":"Manage calendars"}</button><button className="text-button disconnect-google" onClick={()=>disconnectMicrosoft(account.id)}>Disconnect</button></div></div>{expandedMicrosoftAccount===account.id&&<div className="google-calendar-list">{(microsoftCalendars[account.id]||[]).map(calendar=><div className="google-calendar-row" key={calendar.id}><label><input type="checkbox" checked={calendar.isSelected} onChange={event=>selectMicrosoftCalendar(account.id,calendar.id,event.target.checked)}/><span className="google-calendar-name">{calendar.name}{calendar.isPrimary&&<small>Default</small>}</span></label><div className="google-calendar-actions"><span>{calendar.syncStatus==="synced"?"Synced":calendar.syncStatus}</span><button className="text-button" disabled={!calendar.isSelected||syncingCalendar==="microsoft:"+calendar.id} onClick={()=>syncMicrosoftCalendar(account.id,calendar.id)}>{syncingCalendar==="microsoft:"+calendar.id?"Syncing…":"Sync now"}</button></div></div>)}</div>}</div>)}</section>}
        {appInfo?.platform==="macos"&&appleAccounts.length>0&&<section className="connected-accounts"><div className="connected-heading">CONNECTED APPLE CALENDAR</div>{appleAccounts.map(account=><div className="google-account-block" key={account.id}><div className="connected-account"><span className="connected-dot"/><div><strong>{account.displayName}</strong><small>On-device EventKit · {account.status}</small></div><div className="google-account-actions"><button className="text-button" onClick={()=>expandedAppleAccount===account.id?setExpandedAppleAccount(null):loadAppleCalendars(account.id)}>{expandedAppleAccount===account.id?"Hide calendars":"Manage calendars"}</button><button className="text-button disconnect-google" onClick={()=>disconnectApple(account.id)}>Disconnect</button></div></div>{expandedAppleAccount===account.id&&<div className="google-calendar-list">{(appleCalendars[account.id]||[]).map(calendar=><div className="google-calendar-row" key={calendar.id}><label><input type="checkbox" checked={calendar.isSelected} onChange={event=>selectAppleCalendar(account.id,calendar.id,event.target.checked)}/><span className="google-calendar-name">{calendar.name}{calendar.isPrimary&&<small>Default</small>}</span></label><div className="google-calendar-actions"><span>{calendar.syncStatus==="synced"?"Synced":calendar.syncStatus}</span><button className="text-button" disabled={!calendar.isSelected||syncingCalendar==="apple:"+calendar.id} onClick={()=>syncAppleCalendar(account.id,calendar.id)}>{syncingCalendar==="apple:"+calendar.id?"Syncing…":"Sync now"}</button></div></div>)}</div>}</div>)}</section>}
        <footer className="page-footer"><span>Built for people working across time.</span><span>{appInfo?appInfo.name+" "+appInfo.version:"Chronos · local-first"}</span></footer>
      </div>
    </section>

    {googleConnecting&&<div className="modal-backdrop" role="presentation" onMouseDown={event=>{if(event.target===event.currentTarget&&!googleBusy)setGoogleConnecting(false);}}><section className="city-modal google-modal" role="dialog" aria-modal="true" aria-labelledby="google-connect-title">
      <div className="modal-heading"><div><div className="eyebrow">GOOGLE CALENDAR</div><h2 id="google-connect-title">Connect your account</h2></div><button className="icon-button" aria-label="Close" disabled={googleBusy} onClick={()=>setGoogleConnecting(false)}><X size={17}/></button></div>
      <p className="google-intro">Use your Google OAuth desktop client ID. Chronos opens Google sign-in in your browser and returns securely to the app.</p>
      <label className="google-client-label">OAuth client ID<input value={googleClientId} onChange={event=>setGoogleClientId(event.target.value)} placeholder="123...apps.googleusercontent.com" autoComplete="off" spellCheck={false}/></label>
      <div className="google-help">Create an OAuth client in Google Cloud Console with application type <strong>Desktop app</strong>. Enable the Google Calendar API. Chronos uses a local loopback redirect and PKCE; no client secret is required.</div>
      <div className="google-permission"> <strong>Permissions requested</strong><span>View your calendars and events only. Chronos cannot create, edit or delete Google events.</span></div>
      <button className="primary-button google-connect-button" disabled={googleBusy||!googleClientId.trim()} onClick={connectGoogle}>{googleBusy?"Waiting for Google sign-in…":"Continue with Google"} <ArrowUpRight size={15}/></button>
    </section></div>}

    {microsoftConnecting&&<div className="modal-backdrop" role="presentation" onMouseDown={event=>{if(event.target===event.currentTarget&&!microsoftBusy)setMicrosoftConnecting(false);}}><section className="city-modal google-modal" role="dialog" aria-modal="true" aria-labelledby="microsoft-connect-title">
      <div className="modal-heading"><div><div className="eyebrow">MICROSOFT OUTLOOK</div><h2 id="microsoft-connect-title">Connect your account</h2></div><button className="icon-button" aria-label="Close" disabled={microsoftBusy} onClick={()=>setMicrosoftConnecting(false)}><X size={17}/></button></div>
      <p className="google-intro">Use a Microsoft Entra app registration configured as a public client. Chronos opens Microsoft sign-in in your browser and returns through a local PKCE callback.</p>
      <label className="google-client-label">Application (client) ID<input value={microsoftClientId} onChange={event=>setMicrosoftClientId(event.target.value)} placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" autoComplete="off" spellCheck={false}/></label>
      <div className="google-help">In Microsoft Entra admin center, register a desktop/public-client application, enable public client flows, and add delegated Microsoft Graph permissions: Calendars.Read, User.Read and offline_access. Register the loopback redirect http://localhost/oauth2callback under the Mobile and desktop platform. No client secret is required.</div>
      <div className="google-permission"><strong>Permissions requested</strong><span>Read your calendars and events only. Chronos cannot create, edit or delete Outlook events.</span></div>
      <button className="primary-button google-connect-button" disabled={microsoftBusy||!microsoftClientId.trim()} onClick={connectMicrosoft}>{microsoftBusy?"Waiting for Microsoft sign-in…":"Continue with Microsoft"} <ArrowUpRight size={15}/></button>
    </section></div>}

    {isAdding&&<div className="modal-backdrop" role="presentation" onMouseDown={event=>{if(event.target===event.currentTarget)setIsAdding(false);}}><section className="city-modal" role="dialog" aria-modal="true" aria-labelledby="add-city-title">
      <div className="modal-heading"><div><div className="eyebrow">WORLD CLOCKS</div><h2 id="add-city-title">Add a location</h2></div><button className="icon-button" aria-label="Close" onClick={()=>setIsAdding(false)}><X size={17}/></button></div>
      <label className="search-field"><Search size={16}/><input autoFocus value={search} onChange={event=>setSearch(event.target.value)} placeholder="Search city or IANA timezone…"/></label>
      <div className="city-results">{filteredCities.map(city=><button className="city-result" key={city.city+"-"+city.timezone} onClick={()=>addClock(city)}><span className="city-result-icon"><Globe2 size={16}/></span><span className="city-result-name"><strong>{city.city}</strong><small>{city.region} · {city.timezone}</small></span><Plus size={16}/></button>)}{filteredCities.length===0&&<div className="no-results">No matching timezone. Search by IANA identifier, e.g. Europe/Amsterdam.</div>}</div>
      <p className="modal-note">Timezone data is bundled with the app. Search and saved clocks work offline.</p>
    </section></div>}
  </main>;
}
