default_acceptable_timezones = [
    "America/New_York",
    "America/Toronto",
    "America/Vancouver",
    "America/Edmonton",
]

const END_DATE_PREFIX_REGEX = r"(?i)^\s*(?:\[(?:est|estimate|estimated|temp|temporary|tmp)\]|\((?:est|estimate|estimated|temp|temporary|tmp)\)|(?:est|estimate|estimated|temp|temporary|tmp)\s*-\s*)\s*"

function strip_end_date_prefix(summary::AbstractString)
    prefix_match = match(END_DATE_PREFIX_REGEX, summary)
    if prefix_match === nothing
        return summary, false
    end
    return strip(replace(summary, END_DATE_PREFIX_REGEX => "")), true
end

"""
    create_events(events)

Create a Vector of Events from a list of event dictionaries.

# Arguments
- `events::Vector{AbstractDict}`: Vector of event dictionaries from calendar
- `day_type::String`: Either "post_pr" or "pre_pr" to indicate permanent resident status
- `acceptable_timezones`: Vector of acceptable timezone strings
- `filter_to_present::Bool`: If `true`, include events up to the current/most recent
  visit end date, clamping ongoing visits to that date. If `false`, include all events
  (default: `false`)
"""
function create_events(
        events::Vector{T},
        day_type = "post_pr";
        acceptable_timezones = default_acceptable_timezones,
        filter_to_present::Bool = false,
    ) where {T <: AbstractDict}

    event_list = Event[]
    pr_status_enum = day_type == "pre_pr" ? PrePR : PostPR

    # First, add all events to the list
    for event in events
        evt = create_event(
            event,
            pr_status_enum;
            acceptable_timezones = acceptable_timezones,
        )
        push!(event_list, evt)
    end

    # If filter_to_present is true, include events up to the current/most recent visit end date
    if filter_to_present
        cutoff_date = find_current_or_most_recent_end_date(event_list)
        present_events = Event[]
        for event in event_list
            start_date = Dates.Date(event.start_datetime)
            if start_date <= cutoff_date
                end_date = Dates.Date(event.end_datetime)
                adjusted_end = min(end_date, cutoff_date)
                adjusted_end_dt = Dates.DateTime(adjusted_end)
                duration_days = Dates.days(adjusted_end - start_date) + 1.0
                if event.pr_status == PrePR
                    duration_days *= 0.5
                end
                push!(
                    present_events,
                    Event(
                        event.start_datetime,
                        adjusted_end_dt,
                        event.entry_port,
                        event.exit_port,
                        duration_days,
                        event.pr_status,
                        event.notes,
                        event.end_date_estimated,
                    ),
                )
            end
        end
        event_list = present_events
    end

    return event_list
end

"""
    create_event(event, pr_status)

Create an Event object from a dictionary.
"""
function create_event(
        event::AbstractDict,
        pr_status::PRStatus;
        acceptable_timezones = default_acceptable_timezones,
    )
    summary, end_date_estimated = strip_end_date_prefix(string(event["SUMMARY"]))
    entry_port, exit_port = ports(summary)
    start_dt = start_datetime(
        event;
        acceptable_timezones = acceptable_timezones
    )
    end_dt = end_datetime(
        event;
        acceptable_timezones = acceptable_timezones
    )

    duration_days = Dates.days(
        Dates.Date(end_dt) - Dates.Date(start_dt)
    ) + 1.0

    if pr_status == PrePR
        duration_days *= 0.5
    end

    notes = event_notes(event)

    return Event(
        start_dt,
        end_dt,
        entry_port,
        exit_port,
        duration_days,
        pr_status,
        notes,
        end_date_estimated
    )
end

"""
    start_datetime(event::T; acceptable_timezones = default_acceptable_timezones) where {T<:AbstractDict}

Get the start datetime of an event from an iCalendar event dictionary.
"""
function start_datetime(
        event::T;
        acceptable_timezones = default_acceptable_timezones,
    ) where {T <: AbstractDict}
    return get_datetime(
        event,
        "start";
        acceptable_timezones = acceptable_timezones
    )
end

"""
    end_datetime(event::T; acceptable_timezones = default_acceptable_timezones) where {T<:AbstractDict}

Get the end datetime of an event from an iCalendar event dictionary.
"""
function end_datetime(
        event::T;
        acceptable_timezones = default_acceptable_timezones,
    ) where {T <: AbstractDict}
    return get_datetime(
        event,
        "end";
        acceptable_timezones = acceptable_timezones
    )
end

"""
    get_datetime(
        event::T1, type::T2;
        acceptable_timezones = default_acceptable_timezones
    ) where {T1<:AbstractDict, T2<:AbstractString}

Extract and validate the datetime from an iCalendar event dictionary.
"""
function get_datetime(
        event::T1,
        type::T2;
        acceptable_timezones = default_acceptable_timezones,
    ) where {T1 <: AbstractDict, T2 <: AbstractString}
    key_string = "DT" * uppercase(type)
    for k in keys(event)
        if contains(k, "$key_string;VALUE=DATE")
            error(
                "Event $type date is not a datetime\nCheck event: " *
                    string(event["SUMMARY"]) * "; " * k * ": " * string(event[k]),
            )
        end
        if contains(k, "$key_string;TZID")
            if k ∉ map(
                    x -> "$key_string;TZID=" * x,
                    acceptable_timezones,
                )
                error(
                    "Event $type date does not use an acceptable timezone:\n($println(acceptable_timezones))\nCheck event: " *
                        string(event["SUMMARY"]) * "; " * k * ": " *
                        string(event[k]),
                )
            end
            return Dates.DateTime(event[k], Dates.dateformat"yyyymmddTHHMMSS")
        end
    end
    return nothing
end

"""
    ports(summary::T) where {T<:AbstractString}

Get the entry and exit ports of an event summary string.
"""
function ports(summary::T) where {T <: AbstractString}
    all_ports = split(summary, "\\;")
    if length(all_ports) == 1
        return repeat(all_ports, 2)
    end
    return [all_ports[1], all_ports[2]]
end

"""
    ports(event::T) where {T<:AbstractDict}

Get the entry and exit ports of an event.
"""
function ports(event::T) where {T <: AbstractDict}
    summary, _ = strip_end_date_prefix(string(event["SUMMARY"]))
    return ports(summary)
end

"""
    event_notes(event::T) where {T<:AbstractDict}

Get the notes of an event.
"""
function event_notes(event::T) where {T <: AbstractDict}
    if haskey(event, "DESCRIPTION")
        return event["DESCRIPTION"]
    end
    return ""
end

"""
    find_current_or_most_recent_end_date(events::Vector{Event})

Find the end_datetime of the visit that contains today's date.
If today is not within any visit, return the most recent end_datetime.
"""
function find_current_or_most_recent_end_date(events::Vector{Event})
    today = Dates.today()

    # Check if today falls within any visit
    for event in events
        start_date = Dates.Date(event.start_datetime)
        end_date = Dates.Date(event.end_datetime)

        if start_date <= today <= end_date
            if event.end_date_estimated
                return today
            end
            return end_date
        end
    end

    # If today is not within any visit, return the most recent end_datetime
    # that is <= today
    past_events = filter(e -> Dates.Date(e.end_datetime) <= today, events)

    if !isempty(past_events)
        return maximum(e -> Dates.Date(e.end_datetime), past_events)
    else
        # All visits are in the future, return the earliest end_datetime
        if !isempty(events)
            return minimum(e -> Dates.Date(e.end_datetime), events)
        end
    end
    return today
end

"""
    create_time_in_canada_events(url::T) where {T<:AbstractString}

Create a Vector of Events from a calendar URL containing travel events.
"""
function create_time_in_canada_events(
        url::T,
        day_type = "post_pr";
        acceptable_timezones = default_acceptable_timezones,
        filter_to_present::Bool = false,
    ) where {T <: AbstractString}
    @assert in(day_type, ["post_pr", "pre_pr"])
    cal = get_cal(url)

    body = String(cal.body)

    events = split_events(body)

    return create_events(
        events,
        day_type;
        acceptable_timezones = acceptable_timezones,
        filter_to_present = filter_to_present,
    )
end

export default_acceptable_timezones, create_events, create_time_in_canada_events
