using DrWatson
@quickactivate "PRChecker"

using HTTP: HTTP
using Dates: Dates, totaldays
using CSV: CSV
using Try: Try
using DataFrames: DataFrames, IteratorSize, nrow
using Printf: @sprintf

"""
    check_time_requirement(
    	pr_df::T,
    	temp_df::T;
    	min_required_time = 1095,
    	requirement_time_period = 5 * 365,
    	planning_mode = false,
    ) where {T<:DataFrames.AbstractDataFrame}

Check if the time in Canada requirements are met for citizenship. Requires a DataFrame for visits as a Permanent Resident, and one for temporary residence e.g., as visitor, TFW etc. Each day as of temporary residence counts for 0.5 days, up to a total of 365 days contributing to citizenship requirements i.e., 730 days spent in Canada as a temporary visitor, requiring a minimum of 730 days as a permanent resident.
"""
function check_time_requirement(
        pr_df::T,
        temp_df::T,
        application_date::D;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_df = true
    ) where {T <: DataFrames.AbstractDataFrame, D <: Dates.TimeType}
    pr_date = get_pr_date(pr_df)

    check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time,
        max_temp_contribution,
    )

    min_required_time_pct = @sprintf "%.1f" 100 * min_required_time /
        requirement_time_period

    filtered_pr_df =
        create_presence_df(pr_df) |>
        (
        df -> filter_presence_df(
            df,
            application_date;
            requirement_time_period = requirement_time_period,
        )
    )

    filtered_temp_df =
        create_presence_df(temp_df) |>
        (
        df -> filter_presence_df(
            df,
            application_date - Dates.Day(requirement_time_period - 1),
            pr_date - Dates.Day(1),
        )
    )

    total_filtered_df = vcat(filtered_temp_df, filtered_pr_df)
    if print_df
        println(total_filtered_df)
    end
    pr_days_in_canada = sum(filtered_pr_df.presence)
    temp_days_in_canada = sum(filtered_temp_df.presence)
    temp_days_count_in_canada = if temp_days_in_canada / 2 <= max_temp_contribution
        temp_days_in_canada / 2
    else
        max_temp_contribution
    end
    total_days_in_canada = pr_days_in_canada + temp_days_count_in_canada
    pr_total_days = nrow(filtered_pr_df)
    pr_days_in_canada_pct = @sprintf "%.1f" 100 * pr_days_in_canada /
        pr_total_days

    meet_criteria =
        total_days_in_canada >= min_required_time ? true : false

    icon = meet_criteria ? "✅" : "❌"

    println("$('='^65)\n")
    println("$icon Meet criteria: $meet_criteria $icon")
    println("Been in Canada:")
    println(
        "\t- as a temporary resident for $temp_days_in_canada days, which count for $temp_days_count_in_canada days"
    )
    println(
        "\t- as a PR for $pr_days_in_canada out of $pr_total_days days ($pr_days_in_canada_pct%)"
    )
    println("\nThis totals $total_days_in_canada days in Canada")
    println(
        "Needed at least $min_required_time days out of $requirement_time_period days ($min_required_time_pct%)"
    )

    return nothing
end

function get_pr_date(pr_df)
    return Dates.Date(pr_df.start_datetime[begin])
end

function check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time = 1095,
        max_temp_contribution = 365,
    )
    min_pr_contribution = min_required_time - max_temp_contribution
    earliest_application_date = pr_date + Dates.Day(min_pr_contribution)
    if application_date >= earliest_application_date
        return nothing
    end
    return error(
        "Application date $application_date is before the earliest eligible application date of $earliest_application_date"
    )
end

function check_time_requirement(
        df::T;
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = false,
        print_df = true,
    ) where {T <: DataFrames.AbstractDataFrame}
    min_required_time_pct = @sprintf "%.1f" 100 * min_required_time /
        requirement_time_period

    presence_df = create_presence_df(df)
    filtered_df = filter_presence_df(
        presence_df,
        df;
        requirement_time_period = requirement_time_period,
        planning_mode = planning_mode,
    )

    if print_df
        println(filtered_df)
    end
    days_in_canada = sum(filtered_df.presence)
    total_days = nrow(filtered_df)
    days_in_canada_pct = @sprintf "%.1f" 100 * days_in_canada / total_days

    meet_criteria =
        days_in_canada >= min_required_time ? true : false

    icon = meet_criteria ? "✅" : "❌"

    println("=================================\n")
    println("$icon Meet criteria: $meet_criteria $icon")
    println(
        "Been in Canada for $days_in_canada out of $total_days days ($days_in_canada_pct%)"
    )
    println(
        "Needed at least $min_required_time days out of $requirement_time_period days ($min_required_time_pct%)"
    )

    return nothing
end

function filter_presence_df(
        presence_df::T,
        original_df::T;
        requirement_time_period = 5 * 365,
        planning_mode = false,
    ) where {T <: DataFrames.AbstractDataFrame}
    if planning_mode
        # Use the last date in the presence DataFrame (end of last visit)
        end_date = presence_df.date[end]
    else
        # Find the visit that contains today's date, or use the most recent end date
        end_date = find_current_or_most_recent_end_date(original_df)
    end
    @show end_date

    return filter_presence_df(
        presence_df,
        end_date;
        requirement_time_period = requirement_time_period,
    )
end

function filter_presence_df(
        df::T,
        end_date;
        requirement_time_period = 5 * 365,
    ) where {T <: DataFrames.AbstractDataFrame}
    start_date = calculate_start_date(
        df.date[1],
        end_date;
        requirement_time_period = requirement_time_period,
    )

    return filter_presence_df(
        df,
        start_date,
        end_date,
    )
end

function filter_presence_df(
        df::T,
        start_date,
        end_date,
    ) where {T <: DataFrames.AbstractDataFrame}
    pr_status = get_pr_status(df)

    DataFrames.subset!(
        df,
        :date => date -> (date .>= start_date) .& (date .<= end_date),
    )

    for date in start_date:end_date
        if !(date in df.date)
            push!(df, (date = date, presence = false, pr_status = pr_status))
        end
    end

    sort!(df, :date)

    return df
end

function create_presence_df(df::T) where {T <: DataFrames.AbstractDataFrame}
    dates = Vector{Vector{Dates.Date}}(undef, size(df, 1))
    pr_status = get_pr_status(df)

    for (i, row) in pairs(DataFrames.eachrow(df))
        dates[i] =
            Dates.Date(row.start_datetime):Dates.Day(1):Dates.Date(
            row.end_datetime
        )
    end

    presence_df = DataFrames.DataFrame(;
        date = unique(Iterators.flatten(dates)),
        presence = true,
        pr_status = pr_status,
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

function get_pr_status(df::T) where {T <: DataFrames.AbstractDataFrame}
    @assert length(unique(df.pr_status)) == 1
    return df.pr_status[1]
end

"""
    find_current_or_most_recent_end_date(df::T) where {T<:DataFrames.AbstractDataFrame}

Find the end_datetime of the visit that contains today's date.
If today is not within any visit, return the most recent end_datetime.
"""
function find_current_or_most_recent_end_date(
        df::T,
    ) where {T <: DataFrames.AbstractDataFrame}
    today = Dates.today()

    # Check if today falls within any visit
    for row in DataFrames.eachrow(df)
        start_date = Dates.Date(row.start_datetime)
        end_date = Dates.Date(row.end_datetime)

        if start_date <= today <= end_date
            return end_date
        end
    end

    # If today is not within any visit, return the most recent end_datetime
    # that is <= today, or the last end_datetime if all are in the future
    past_visits = filter(
        row -> Dates.Date(row.end_datetime) <= today,
        df,
    )

    if nrow(past_visits) > 0
        return Dates.Date(past_visits.end_datetime[end])
    else
        # All visits are in the future, return the earliest end_datetime
        return Dates.Date(df.end_datetime[1])
    end
end

"""
    create_time_in_canada_csv(
        df::T; outdir = outdir()
    ) where {T<:DataFrames.AbstractDataFrame}

Run the PR checker and write the results to a CSV file.
"""
function create_time_in_canada_csv(
        df::T; dir = outdir()
    ) where {T <: DataFrames.AbstractDataFrame}
    check_outdir(dir)

    return CSV.write(joinpath(dir, "time-in-canada.csv"), df)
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

"""
    check_outdir()

Create the output directory if it doesn't exist.
"""
function check_outdir(outdir::T) where {T <: AbstractString}
    return if !isdir(outdir)
        mkpath(outdir)
    end
end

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
