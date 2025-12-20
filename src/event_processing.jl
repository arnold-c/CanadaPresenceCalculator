default_acceptable_timezones = [
    "America/New_York",
    "America/Toronto",
    "America/Vancouver",
    "America/Edmonton",
]

"""
    create_df(events)

Create a DataFrame from a list of events.
The output DataFrame has the following columns:

  - `start_datetime`::`DateTime`
  - `end_datetime`::`DateTime`
  - `entry_port`::String
  - `exit_port`::String
  - `duration_days`::Int
  - `notes`::String
  - `cumulative_duration`::Int

# Arguments
- `events::Vector{AbstractDict}`: Vector of event dictionaries from calendar
- `day_type::String`: Either "post_pr" or "pre_pr" to indicate permanent resident status
- `acceptable_timezones`: Vector of acceptable timezone strings
- `filter_to_present::Bool`: If `true`, only include events where end_datetime <= today's date.
  If `false`, include all events (default: `false`)
"""
function create_df(
        events::Vector{T},
        day_type = "post_pr";
        acceptable_timezones = default_acceptable_timezones,
        filter_to_present::Bool = false,
    ) where {T <: AbstractDict}
    df = DataFrames.DataFrame(;
        start_datetime = Dates.DateTime[],
        end_datetime = Dates.DateTime[],
        entry_port = String[],
        exit_port = String[],
        duration_days = Float64[],
        pr_status = String[],
        notes = String[],
    )

    # First, add all events to the DataFrame
    for event in events
        add_event_to_df!(
            df,
            event,
            day_type;
            acceptable_timezones = acceptable_timezones,
        )
    end

    # If filter_to_present is true, filter to only include events up to the current/most recent visit end date
    if filter_to_present
        cutoff_date = find_current_or_most_recent_end_date(df)
        DataFrames.subset!(
            df,
            :end_datetime => end_dt -> Dates.Date.(end_dt) .<= cutoff_date,
        )
    end

    df[!, :cumulative_duration] = cumsum(df[!, :duration_days])

    DataFrames.select!(df, DataFrames.Not(:notes), :notes)

    return df
end

"""
    add_event_to_df!(df, event)

Add an event to a DataFrame.
It should contain information on the start and end datetime of the event, and entry and exit ports.

# Arguments
- `df::AbstractDataFrame`: DataFrame to add the event to
- `event::AbstractDict`: Event dictionary from calendar
- `day_type::String`: Either "post_pr" or "pre_pr" to indicate permanent resident status
- `acceptable_timezones`: Vector of acceptable timezone strings
"""
function add_event_to_df!(
        df::T1,
        event::T2,
        day_type = "post_pr";
        acceptable_timezones = default_acceptable_timezones,
    ) where {T1 <: DataFrames.AbstractDataFrame, T2 <: AbstractDict}
    entry_port, exit_port = ports(event)
    start_dt = start_datetime(
        event;
        acceptable_timezones = acceptable_timezones
    )
    end_dt = end_datetime(
        event;
        acceptable_timezones = acceptable_timezones

    )

    duration_days =
        Dates.days(
        Dates.Date(end_dt) - Dates.Date(start_dt)
    ) + 1.0
    if day_type == "pre_pr"
        duration_days *= 0.5
    end
    notes = event_notes(event)

    details = (;
        start_datetime = start_dt,
        end_datetime = end_dt,
        entry_port,
        exit_port,
        duration_days,
        pr_status = day_type,
        notes,
    )
    push!(df, details)

    return nothing
end

"""
    start_datetime(event::T; acceptable_timezones = default_acceptable_timezones) where {T<:AbstractDict}

Get the start datetime of an event from an iCalendar event dictionary.

# Arguments
- `event::AbstractDict`: Event dictionary from calendar
- `acceptable_timezones`: Vector of acceptable timezone strings (default: North American timezones)

# Returns
`DateTime`: The start datetime of the event

# Throws
`ErrorException`: If the event uses a date instead of datetime, or if the timezone is not acceptable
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

# Arguments
- `event::AbstractDict`: Event dictionary from calendar
- `acceptable_timezones`: Vector of acceptable timezone strings (default: North American timezones)

# Returns
`DateTime`: The end datetime of the event

# Throws
`ErrorException`: If the event uses a date instead of datetime, or if the timezone is not acceptable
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

Searches for the appropriate datetime field (DTSTART or DTEND) in the event dictionary,
validates that it uses a datetime (not just a date), and verifies the timezone is acceptable.

# Arguments
- `event::AbstractDict`: Event dictionary from calendar
- `type::AbstractString`: Either "start" or "end" to specify which datetime to extract
- `acceptable_timezones`: Vector of acceptable timezone strings (default: North American timezones)

# Returns
`DateTime`: The parsed datetime from the event, or `nothing` if no datetime field is found

# Throws
`ErrorException`: If the event uses a date instead of datetime (VALUE=DATE), or if the
timezone is not in the acceptable timezones list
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
    ports(event::T) where {T<:AbstractDict}

Get the entry and exit ports of an event.
If only one port is specified in the calendar title, it is used as both the entry and exit port.
"""
function ports(event::T) where {T <: AbstractDict}
    all_ports = split(event["SUMMARY"], "\\;")
    if length(all_ports) == 1
        return repeat(all_ports, 2)
    end
    return [all_ports[1], all_ports[2]]
end

"""
    event_notes(event::T) where {T<:AbstractDict}

Get the notes of an event.
If no notes are present, an empty string is returned.
"""
function event_notes(event::T) where {T <: AbstractDict}
    if haskey(event, "DESCRIPTION")
        return event["DESCRIPTION"]
    end
    return ""
end

"""
    create_time_in_canada_df(url::T) where {T<:AbstractString}

Create a DataFrame from a calendar URL containing travel events.

# Arguments
- `url::AbstractString`: URL to the iCalendar file
- `day_type::String`: Either "post_pr" or "pre_pr" to indicate permanent resident status
- `acceptable_timezones`: Vector of acceptable timezone strings (default: North American timezones)
- `filter_to_present::Bool`: If `true`, only include events up to the end_datetime of today's date.
  If `false`, include all events in the calendar (default: `false`)
"""
function create_time_in_canada_df(
        url::T,
        day_type = "post_pr";
        acceptable_timezones = default_acceptable_timezones,
        filter_to_present::Bool = false,
    ) where {T <: AbstractString}
    @assert in(day_type, ["post_pr", "pre_pr"])
    cal = get_cal(url)

    body = String(cal.body)

    events = split_events(body)

    return create_df(
        events,
        day_type;
        acceptable_timezones = acceptable_timezones,
        filter_to_present = filter_to_present,
    )
end

export default_acceptable_timezones, create_df, create_time_in_canada_df
