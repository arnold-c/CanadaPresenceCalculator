using Dates: Dates
using DataFrames: DataFrames
using Try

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
    split_events(body)

Split the body of an iCalendar string into events, returning a vector of dictionaries for each event.
Calls the internal function `_split_events()` to handle errors.
"""
function split_events(body)
    events = _split_events(body)
    if Try.iserr(events)
        Try.unwrap_err(events)
    end
    return Try.unwrap(events)
end

"""
    _split_events(body)
"""
function _split_events(body)
    event_starts = getindex.(findall("BEGIN:VEVENT", body), 1)

    n_events = length(event_starts)
    n_events == 0 &&
        return Try.Err(
        "no events found in body: " * first(body, 500)
    )

    event_ends =
        getindex.(findall("END:VEVENT", body), length("END:VEVENT")) .+ 1

    events = Vector{Dict{String, Any}}(undef, n_events)
    for i in 1:n_events
        event = @view(body[event_starts[i]:(event_ends[i] - 1)])
        events[i] = cal_to_dict(event)
    end
    return Try.Ok(events)
end

"""
    cal_to_dict(event)

Convert an iCalendar event SubString to a dictionary.
"""
function cal_to_dict(event)
    d = Dict{String, Any}()
    for line in split(event, "\r\n")
        k, v = split(line, ":")
        if k in ["BEGIN", "END", "STATUS", "SEQUENCE"]
            continue
        end
        d[k] = v
    end
    return d
end

"""
    start_datetime(event::T) where {T<:AbstractDict}

Get the start datetime of an event.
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
    end_datetime(event::T) where {T<:AbstractDict}

Get the end datetime of an event.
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
        acceptable_timezones = ["America/New_York", "America/Toronto"]
    ) where {T1<:AbstractDict,T2<:AbstractString}

Get the datetime of an event, returning an error if the timezone is not an acceptable timezone (defaults to East Coast USA).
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
