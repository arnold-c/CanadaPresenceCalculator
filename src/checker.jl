using DrWatson
@quickactivate "PRChecker"

using HTTP: HTTP
using Dates: Dates
using CSV: CSV
using Try: Try
using DataFrames: DataFrames, IteratorSize

function check_time_requirement(
    df::T; min_required_time = 730, requirement_time_period = 5 * 365
) where {T<:DataFrames.AbstractDataFrame}
    filtered_df =
        create_presence_df(df) |>
        (
            df -> filter_presence_df(
                df; requirement_time_period = requirement_time_period
            )
        )

    @show filtered_df
    days_in_canada = sum(filtered_df.presence)

    meet_criteria =
        days_in_canada >= min_required_time ? true : false

    icon = meet_criteria ? "✅" : "❌"

    println("=================================\n")
    println("$icon Meet criteria: $meet_criteria $icon")
    println("Been in Canada for $days_in_canada days")
    println(
        "Needed at least $min_required_time days out of $requirement_time_period days"
    )

    return meet_criteria
end

function filter_presence_df(
    df::T;
    requirement_time_period = 5 * 365,
) where {T<:DataFrames.AbstractDataFrame}
    end_date = calculate_end_date(df.date[end])

    start_date = calculate_start_date(
        df.date[1],
        end_date;
        requirement_time_period = requirement_time_period,
    )

    DataFrames.subset!(
        df,
        :date => date -> (date .>= start_date) .& (date .<= end_date),
    )

    for date in start_date:end_date
        if !(date in df.date)
            push!(df, (date = date, presence = false))
        end
    end

    sort!(df, :date)

    return df
end

function create_presence_df(df::T) where {T<:DataFrames.AbstractDataFrame}
    dates = Vector{Vector{Dates.Date}}(undef, size(df, 1))

    for (i, row) in pairs(DataFrames.eachrow(df))
        dates[i] =
            Dates.Date(row.start_datetime):Dates.Day(1):Dates.Date(
                row.end_datetime
            )
    end

    presence_df = DataFrames.DataFrame(;
        date = unique(Iterators.flatten(dates)),
        presence = true,
    )
    return presence_df
end

function calculate_end_date(last_exit_date)
    today = Dates.today()
    if today < last_exit_date
        return today
    end
    return last_exit_date
end

function calculate_start_date(
    entry_date, end_date; requirement_time_period = 5 * 365
)
    if end_date - Dates.Day(requirement_time_period) > entry_date
        return end_date - Dates.Day(requirement_time_period) + Dates.Day(1)
    end
    return entry_date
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
