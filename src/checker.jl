using DrWatson
@quickactivate "PRChecker"

using HTTP: HTTP
using Dates: Dates
using CSV: CSV
using Try: Try

function check_time_requirement(
    df::T; min_time = 730, last_days = 5 * 365
) where {T<:DataFrames.AbstractDataFrame}
end

"""
    create_time_in_canada_csv(
        df::T; outdir = outdir()
    ) where {T<:DataFrames.AbstractDataFrame}

Run the PR checker and write the results to a CSV file.
"""
function create_time_in_canada_csv(
    df::T; dir = outdir()
) where {T<:DataFrames.AbstractDataFrame}
    check_outdir(dir)

    return CSV.write(joinpath(dir, "time-in-canada.csv"), df)
end

"""
    create_time_in_canada_df(url::T) where {T<:AbstractString}
"""
function create_time_in_canada_df(url::T) where {T<:AbstractString}
    cal = get_cal(url)

    body = String(cal.body)

    events = split_events(body)

    return create_df(events)
end

"""
    check_outdir()

Create the output directory if it doesn't exist.
"""
function check_outdir(outdir::T) where {T<:AbstractString}
    if !isdir(outdir)
        mkpath(outdir)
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
