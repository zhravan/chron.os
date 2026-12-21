//! Microsoft Graph calendar adapter with calendar pagination and per-calendar delta links.
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde::Deserialize;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use crate::{domain::{CalendarEvent, EventStatus, EventTime, ProviderCalendar, ProviderEventIdentity, ResponseStatus},providers::ProviderError};

const GRAPH_ROOT: &str = "https://graph.microsoft.com/v1.0";
pub const SYNC_QUERY_FINGERPRINT: &str = "microsoft-events-delta-v1:calendarView;prefer-immutable-id";
#[derive(Clone)]
pub struct MicrosoftCalendarApi { client: reqwest::Client }
impl Default for MicrosoftCalendarApi { fn default() -> Self { Self { client: reqwest::Client::new() } } }

#[derive(Deserialize)]
struct CalendarListResponse { value: Option<Vec<CalendarItem>>, #[serde(rename="@odata.nextLink")] next_link: Option<String> }
#[derive(Deserialize)]
struct CalendarItem { id: String, name: Option<String>, color: Option<String>, is_default_calendar: Option<bool> }
#[derive(Deserialize)]
struct DeltaResponse { value: Option<Vec<GraphEvent>>, #[serde(rename="@odata.nextLink")] next_link: Option<String>, #[serde(rename="@odata.deltaLink")] delta_link: Option<String> }
#[derive(Deserialize, Clone)]
#[serde(rename_all="camelCase")]
struct GraphDateTime { date_time: Option<String>, time_zone: Option<String> }
#[derive(Deserialize, Clone)]
#[serde(rename_all="camelCase")]
struct GraphLocation { display_name: Option<String> }
#[derive(Deserialize, Clone)]
#[serde(rename_all="camelCase")]
struct GraphResponseStatus { response: Option<String> }
#[derive(Deserialize, Clone)]
#[serde(rename_all="camelCase")]
struct GraphOnlineMeeting { join_url: Option<String> }
#[derive(Deserialize, Clone)]
#[serde(rename_all="camelCase")]
struct GraphEvent {
    id: String, subject: Option<String>, body_preview: Option<String>, start: Option<GraphDateTime>, end: Option<GraphDateTime>,
    is_all_day: Option<bool>, is_cancelled: Option<bool>, show_as: Option<String>, response_status: Option<GraphResponseStatus>,
    location: Option<GraphLocation>, online_meeting: Option<GraphOnlineMeeting>,
    #[serde(rename="type")] event_type: Option<String>,
    series_master_id: Option<String>, original_start: Option<String>, last_modified_date_time: Option<String>,
    #[serde(rename="@removed")] removed: Option<serde_json::Value>,
}

impl MicrosoftCalendarApi {
    pub async fn list_calendars(&self, access_token: &str) -> Result<Vec<ProviderCalendar>, ProviderError> {
        let mut url = Some(format!("{GRAPH_ROOT}/me/calendars?$top=100"));
        let mut calendars = Vec::new();
        while let Some(current) = url {
            let response = self.client.get(&current).bearer_auth(access_token).send().await.map_err(|_| ProviderError::NetworkUnavailable)?;
            let page = decode_response::<CalendarListResponse>(response).await?;
            calendars.extend(page.value.unwrap_or_default().into_iter().map(|item| ProviderCalendar {
                provider_calendar_id:item.id, name:item.name.unwrap_or_else(||"Untitled calendar".into()), description:None,
                color:item.color, access_role:None, is_primary:item.is_default_calendar.unwrap_or(false),
            }));
            url = page.next_link;
        }
        Ok(calendars)
    }

    pub async fn sync_calendar(&self, access_token:&str, account_id:&str, calendar:&ProviderCalendar, cursor:Option<&str>) -> Result<crate::providers::SyncBatch,ProviderError> {
        let mut url = Some(match cursor {
            Some(link)=>link.to_string(),
            None=>{
                let start=(Utc::now()-chrono::Duration::days(365)).format("%Y-%m-%dT00:00:00Z");
                let end=(Utc::now()+chrono::Duration::days(730)).format("%Y-%m-%dT00:00:00Z");
                format!("{GRAPH_ROOT}/me/calendars/{}/calendarView/delta?startDateTime={start}&endDateTime={end}",
                    utf8_percent_encode(&calendar.provider_calendar_id, NON_ALPHANUMERIC))
            },
        });
        let mut changed_events=Vec::new(); let mut removed_events=Vec::new(); let mut delta_link=None;
        while let Some(current)=url {
            let response=self.client.get(&current).bearer_auth(access_token).header("Prefer","IdType=\"ImmutableId\"").send().await.map_err(|_|ProviderError::NetworkUnavailable)?;
            let page=decode_response::<DeltaResponse>(response).await?;
            for item in page.value.unwrap_or_default() {
                if item.removed.is_some() {
                    removed_events.push(ProviderEventIdentity{account_id:account_id.into(),calendar_id:calendar.provider_calendar_id.clone(),provider_event_id:item.id,occurrence_id:String::new()});
                } else if item.is_cancelled.unwrap_or(false) {
                    removed_events.push(event_identity(account_id,&calendar.provider_calendar_id,&item));
                } else { changed_events.push(map_event(account_id,&calendar.provider_calendar_id,item)?); }
            }
            url=page.next_link;
            if url.is_none(){delta_link=page.delta_link;}
        }
        Ok(crate::providers::SyncBatch{changed_events,removed_events,next_cursor:delta_link,has_more:false,requires_full_resync:false})
    }
}

async fn decode_response<T:for<'de>Deserialize<'de>>(response:reqwest::Response)->Result<T,ProviderError>{
    let status=response.status();
    if status.is_success(){return response.json::<T>().await.map_err(|_|ProviderError::InvalidResponse);}
    if status==reqwest::StatusCode::GONE{return Err(ProviderError::CursorInvalid);}
    if status==reqwest::StatusCode::UNAUTHORIZED{return Err(ProviderError::AuthenticationRequired);}
    if status==reqwest::StatusCode::FORBIDDEN{return Err(ProviderError::PermissionDenied);}
    if status==reqwest::StatusCode::TOO_MANY_REQUESTS{
        let retry=response.headers().get(reqwest::header::RETRY_AFTER).and_then(|v|v.to_str().ok()).and_then(|v|v.parse::<u64>().ok());
        return Err(ProviderError::RateLimited{retry_after_seconds:retry});
    }
    if status==reqwest::StatusCode::BAD_REQUEST{
        let body=response.text().await.unwrap_or_default();
        if body.contains("SyncStateNotFound")||body.contains("syncStateNotFound")||body.contains("InvalidDeltaToken"){return Err(ProviderError::CursorInvalid);}
        return Err(ProviderError::Other(format!("Microsoft Graph rejected the request: {body}")));
    }
    if status.is_server_error(){return Err(ProviderError::ProviderUnavailable);}
    Err(ProviderError::Other(format!("Microsoft Graph returned HTTP {}",status.as_u16())))
}

fn iana_timezone(value:Option<&str>)->&'static str{
    match value.unwrap_or("UTC"){
        "India Standard Time"=>"Asia/Kolkata","Eastern Standard Time"=>"America/New_York","Central Standard Time"=>"America/Chicago",
        "Mountain Standard Time"=>"America/Denver","Pacific Standard Time"=>"America/Los_Angeles","GMT Standard Time"=>"Europe/London",
        "W. Europe Standard Time"=>"Europe/Berlin","Tokyo Standard Time"=>"Asia/Tokyo","AUS Eastern Standard Time"=>"Australia/Sydney",
        "UTC"=>"UTC",_=>"UTC",
    }
}
fn parse_graph_datetime(value:&GraphDateTime)->Result<DateTime<Utc>,ProviderError>{
    let raw=value.date_time.as_deref().ok_or(ProviderError::InvalidResponse)?;
    if let Ok(parsed)=DateTime::parse_from_rfc3339(raw){return Ok(parsed.with_timezone(&Utc));}
    let local=NaiveDateTime::parse_from_str(raw,"%Y-%m-%dT%H:%M:%S%.f")
        .or_else(|_|NaiveDateTime::parse_from_str(raw,"%Y-%m-%dT%H:%M:%S")).map_err(|_|ProviderError::InvalidResponse)?;
    let zone:chrono_tz::Tz=iana_timezone(value.time_zone.as_deref()).parse().unwrap_or(chrono_tz::UTC);
    match zone.from_local_datetime(&local){
        chrono::LocalResult::Single(v)=>Ok(v.with_timezone(&Utc)),
        chrono::LocalResult::Ambiguous(a,_)=>Ok(a.with_timezone(&Utc)),
        chrono::LocalResult::None=>Err(ProviderError::InvalidResponse),
    }
}
fn event_identity(account_id:&str,calendar_id:&str,item:&GraphEvent)->ProviderEventIdentity{
    ProviderEventIdentity{account_id:account_id.into(),calendar_id:calendar_id.into(),provider_event_id:item.id.clone(),occurrence_id:item.original_start.clone().unwrap_or_default()}
}
fn map_event(account_id:&str,calendar_id:&str,item:GraphEvent)->Result<CalendarEvent,ProviderError>{
    let start=item.start.as_ref().ok_or(ProviderError::InvalidResponse)?;
    let end=item.end.as_ref().ok_or(ProviderError::InvalidResponse)?;
    let time=if item.is_all_day.unwrap_or(false){
        let a=start.date_time.as_deref().and_then(|v|v.get(..10)).ok_or(ProviderError::InvalidResponse)?;
        let b=end.date_time.as_deref().and_then(|v|v.get(..10)).ok_or(ProviderError::InvalidResponse)?;
        EventTime::AllDay{start_date:NaiveDate::parse_from_str(a,"%Y-%m-%d").map_err(|_|ProviderError::InvalidResponse)?,end_date_exclusive:NaiveDate::parse_from_str(b,"%Y-%m-%d").map_err(|_|ProviderError::InvalidResponse)?}
    }else{
        EventTime::Timed{start_at_utc:parse_graph_datetime(start)?,end_at_utc:parse_graph_datetime(end)?,timezone_id:Some(iana_timezone(start.time_zone.as_deref()).into())}
    };
    time.validate().map_err(|_|ProviderError::InvalidResponse)?;
    let status=if item.is_cancelled.unwrap_or(false){EventStatus::Cancelled}else if item.show_as.as_deref()==Some("tentative"){EventStatus::Tentative}else{EventStatus::Confirmed};
    let response_status=item.response_status.as_ref().and_then(|v|v.response.as_deref()).and_then(|v|match v{
        "accepted"=>Some(ResponseStatus::Accepted),"declined"=>Some(ResponseStatus::Declined),
        "tentativelyAccepted"=>Some(ResponseStatus::Tentative),"notResponded"=>Some(ResponseStatus::NeedsAction),
        "organizer"=>Some(ResponseStatus::Organizer),_=>None,
    });
    let updated=item.last_modified_date_time.as_deref().and_then(|v|DateTime::parse_from_rfc3339(v).ok()).map(|v|v.with_timezone(&Utc));
    let meeting_url=item.online_meeting.as_ref().and_then(|v|v.join_url.clone());
    Ok(CalendarEvent{identity:event_identity(account_id,calendar_id,&item),recurring_event_id:item.series_master_id.clone(),
        title:item.subject.unwrap_or_else(||"(No title)".into()),description:item.body_preview,time,status,response_status,
        location:item.location.and_then(|v|v.display_name),meeting_url,provider_version:item.event_type,provider_updated_at:updated})
}

#[cfg(test)]
mod tests{
    use super::{map_event,parse_graph_datetime,GraphDateTime,GraphEvent};
    fn sample()->GraphEvent{GraphEvent{id:"event-1".into(),subject:Some("Design review".into()),body_preview:None,
        start:Some(GraphDateTime{date_time:Some("2026-12-21T10:00:00.0000000".into()),time_zone:Some("India Standard Time".into())}),
        end:Some(GraphDateTime{date_time:Some("2026-12-21T11:00:00.0000000".into()),time_zone:Some("India Standard Time".into())}),
        is_all_day:Some(false),is_cancelled:Some(false),show_as:Some("busy".into()),response_status:None,location:None,
        online_meeting:None,event_type:Some("singleInstance".into()),series_master_id:None,original_start:None,last_modified_date_time:None,removed:None}}
    #[test] fn maps_windows_timezone_to_utc(){let value=parse_graph_datetime(sample().start.as_ref().unwrap()).unwrap();assert_eq!(value.to_rfc3339(),"2026-12-21T04:30:00+00:00");}
    #[test] fn maps_timed_event_and_identity(){let value=map_event("account","calendar",sample()).unwrap();assert_eq!(value.title,"Design review");assert_eq!(value.identity.provider_event_id,"event-1");}
    #[test] fn maps_all_day_events_as_exclusive_date_ranges(){
        let mut value=sample(); value.is_all_day=Some(true);
        value.start.as_mut().unwrap().date_time=Some("2026-12-25T00:00:00.0000000".into());
        value.end.as_mut().unwrap().date_time=Some("2026-12-26T00:00:00.0000000".into());
        let mapped=map_event("account","calendar",value).unwrap();
        assert!(matches!(mapped.time,crate::domain::EventTime::AllDay{..}));
    }
    #[test] fn retains_recurring_occurrence_identity(){
        let mut value=sample(); value.series_master_id=Some("series-1".into());
        value.original_start=Some("2026-12-21T10:00:00Z".into());
        let mapped=map_event("account","calendar",value).unwrap();
        assert_eq!(mapped.recurring_event_id.as_deref(),Some("series-1"));
        assert_eq!(mapped.identity.occurrence_id,"2026-12-21T10:00:00Z");
    }
}
