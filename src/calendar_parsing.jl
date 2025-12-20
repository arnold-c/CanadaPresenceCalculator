"""
    get_cal(url::T) where {T<:AbstractString}

Get the content of the URL.
Uses `Try.jl` and calls the internal function `_get_cal()` to handle errors.
"""
function get_cal(url::T) where {T <: AbstractString}
    cal_result = _get_cal(url)

    if Try.iserr(cal_result)
        Try.unwrap_err(cal_result)
    end

    return Try.unwrap(cal_result)
end

"""
    _get_cal(url::T) where {T<:AbstractString}

Internal function to fetch calendar content from a URL with error handling.

Validates that the URL uses HTTPS protocol and attempts to fetch the content.

# Arguments
- `url::AbstractString`: URL to the iCalendar file

# Returns
`Try.Result`: A `Try.Ok` containing the HTTP response if successful, or a `Try.Err`
containing the error if the URL is insecure or the request fails
"""
function _get_cal(url::T) where {T <: AbstractString}
    if !startswith(url, "https://")
        return Try.Err(DomainError(url, "Insecure protocol!"))
    end
    try
        return Try.Ok(HTTP.get(url))
    catch e
        return Try.Err(e)
    end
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

Internal function to parse iCalendar body text and extract individual events.

Searches for "BEGIN:VEVENT" and "END:VEVENT" markers to identify event boundaries,
then converts each event substring to a dictionary.

# Arguments
- `body::String`: The iCalendar file body text

# Returns
`Try.Result`: A `Try.Ok` containing a vector of event dictionaries if successful,
or a `Try.Err` if no events are found in the body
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

Parses iCalendar event text by splitting on line breaks and extracting key-value pairs.
Filters out metadata fields (BEGIN, END, STATUS, SEQUENCE) that are not needed.

# Arguments
- `event::SubString`: iCalendar event text substring

# Returns
`Dict{String, Any}`: Dictionary mapping iCalendar field names to their values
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

export get_cal, split_events
