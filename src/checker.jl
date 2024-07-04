using DrWatson
@quickactivate "PRChecker"

using HTTP: HTTP
using Dates: Dates
using CSV: CSV
using Try: Try

"""
    run_checker(url::T) where {T<:AbstractString}

Run the PR checker and write the results to a CSV file.
"""
function run_checker(url::T) where {T<:AbstractString}
    cal = get_cal(url)

    body = String(cal.body)

    events = split_events(body)

    df = create_df(events)

    check_outdir()

    return CSV.write(outdir("time-in-canada.csv"), df)
end

"""
    check_outdir()

Create the output directory if it doesn't exist.
"""
function check_outdir()
    if !isdir(outdir())
        mkpath(outdir())
    end
end

"""
    get_cal(url::T) where {T<:AbstractString}

Get the content of the URL.
Uses `Try.jl` and calls the internal function `_get_cal()` to handle errors.
"""
function get_cal(url::T) where {T<:AbstractString}
    cal_result = _get_cal(url)

    if Try.iserr(cal_result)
        Try.unwrap_err(cal_result)
    end

    return Try.unwrap(cal_result)
end

function _get_cal(url::T) where {T<:AbstractString}
    if !startswith(url, "https://")
        return Try.Err(DomainError(url, "Insecure protocol!"))
    end
    try
        return Try.Ok(HTTP.get(url))
    catch e
        return Try.Err(e)
    end
end
