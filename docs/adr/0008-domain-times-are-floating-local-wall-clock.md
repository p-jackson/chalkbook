# Domain times are floating local wall-clock, with no time zone stored

The times a person sees (a Session's start and end, a Set's logged-at) are stored as the **wall-clock time they saw**, in `INTEGER` milliseconds encoded as if it were UTC, and are never converted. In Rust this is `LocalDateTime`, and its columns end in `_local` (`started_local`, `ended_local`, `logged_local`). A Session done on a Wednesday reads Wednesday forever, wherever the person later looks at it, and days and Monday-to-Sunday weeks for Progress are bucketed straight from the stored value. System bookkeeping (Login expiry, invite expiry, `created_at`, `archived_at`, `deleted_at`, the purge) uses real UTC `Instant`s from our `Clock`. "Local now" for stamping is UTC now plus the browser's offset in minutes, read from a `utc_offset` cookie that the document shell writes on every page load (0 when missing). The offset is used once and never stored.

## Considered Options

- **UTC instants plus a per-user IANA time zone:** rejected. A Session's day would change when the user changed the setting, and it adds an Account setting with a default that has to come from somewhere.
- **UTC instants shown in the browser's current zone:** rejected. Travelling would move past Sessions to other days and weeks, and server-built SVG charts would need the zone at render time anyway.
- **A hidden form field carrying the client's time or offset:** rejected in favour of the cookie. Reads need "local now" too (the left-open prompt, "this week" on Progress, the default Session date), and a field only arrives with writes. The cookie keeps our `Clock` as the only time source.

## Consequences

- The real instant of a Session can't be recovered later. Changing this decision can't fix past data.
- Travel can put two Sessions on one day or make them look out of order. Accepted.
- A DST change during a Session makes its time spent off by an hour. Accepted.
- Never compare a `LocalDateTime` with an `Instant`. The two newtypes exist so the compiler stops that.
- Playwright fixes `timezoneId`, and the frozen `Clock` fixes "local now".
