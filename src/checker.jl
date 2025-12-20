using HTTP: HTTP
using Dates: Dates, totaldays
using CSV: CSV
using Try: Try
using DataFrames: DataFrames, IteratorSize, nrow
using Printf: @sprintf

"""
    forecast_eligible_date(
        pr_df::T,
        temp_df::T;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_results = true,
    ) where {T<:DataFrames.AbstractDataFrame}

Forecast the first eligible date for citizenship application based on current calendar events.
If the conditions cannot be met within the existing calendar entries, forecasts the eligible
date assuming continuous presence in Canada from the last entry onwards.

# Arguments
- `pr_df::AbstractDataFrame`: DataFrame containing permanent resident visit records
- `temp_df::AbstractDataFrame`: DataFrame containing temporary resident visit records
- `min_required_time::Int`: Minimum days required for citizenship (default: 1095)
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `max_temp_contribution::Int`: Maximum days from temporary residence that count (default: 365)
- `print_results::Bool`: Whether to print formatted results (default: true)

# Returns
A named tuple with:
- `eligible_date::Date`: The forecasted eligible date for citizenship application
- `days_needed::Int`: Additional days needed if continuing from last entry (0 if already eligible)
- `can_meet_with_current_events::Bool`: Whether eligibility can be met with existing calendar events

# Example
```julia
result = forecast_eligible_date(pr_df, temp_df)
println("Eligible date: ", result.eligible_date)
```
"""
function forecast_eligible_date(
        pr_df::T,
        temp_df::T;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_results = true,
    ) where {T <: DataFrames.AbstractDataFrame}
    pr_date = get_pr_date(pr_df)

    # Calculate the earliest possible application date based on PR date
    min_pr_contribution = min_required_time - max_temp_contribution
    earliest_possible_date = pr_date + Dates.Day(min_pr_contribution)

    # Get the last event end date from the calendar
    last_pr_end = Dates.Date(pr_df.end_datetime[end])
    last_temp_end = if nrow(temp_df) > 0
        Dates.Date(temp_df.end_datetime[end])
    else
        Dates.Date(0)
    end
    last_event_end = max(last_pr_end, last_temp_end)

    # Try to find an eligible date within the existing calendar events
    # Start from the earliest possible date and check each day
    search_start = max(earliest_possible_date, Dates.today())
    search_end = last_event_end

    for candidate_date in search_start:Dates.Day(1):search_end
        if is_eligible_on_date(
                pr_df,
                temp_df,
                candidate_date;
                min_required_time = min_required_time,
                requirement_time_period = requirement_time_period,
                max_temp_contribution = max_temp_contribution,
            )
            result = (
                eligible_date = candidate_date,
                days_needed = 0,
                can_meet_with_current_events = true,
            )

            if print_results
                print_forecast_results(result, min_required_time, requirement_time_period)
            end

            return result
        end
    end

    # If we can't meet the requirements with existing events,
    # calculate when we would be eligible assuming continuous presence from last entry
    if print_results
        println("⚠️  Cannot meet citizenship requirements with current calendar entries.")
        println("Forecasting eligibility assuming continuous presence in Canada from last entry...")
    end

    # Calculate days accumulated up to the last event
    days_accumulated = calculate_days_at_date(
        pr_df,
        temp_df,
        last_event_end;
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
    )

    days_still_needed = min_required_time - days_accumulated

    # The eligible date is the last event end + days still needed
    forecasted_eligible_date = last_event_end + Dates.Day(days_still_needed)

    # Make sure it's not before the earliest possible date
    forecasted_eligible_date = max(forecasted_eligible_date, earliest_possible_date)

    result = (
        eligible_date = forecasted_eligible_date,
        days_needed = days_still_needed,
        can_meet_with_current_events = false,
    )

    if print_results
        print_forecast_results(result, min_required_time, requirement_time_period)
    end

    return result
end

"""
    print_forecast_results(result, min_required_time, requirement_time_period)

Print formatted forecast results to the console.

Displays the forecasted eligible date and additional information based on whether 
eligibility can be met with current calendar events or requires continuous presence.

# Arguments
- `result::NamedTuple`: Result from `forecast_eligible_date` containing `eligible_date`, 
  `days_needed`, and `can_meet_with_current_events`
- `min_required_time::Int`: Minimum days required for citizenship
- `requirement_time_period::Int`: Time period in days to consider
"""
function print_forecast_results(result, min_required_time, requirement_time_period)
    min_required_time_pct = @sprintf "%.1f" 100 * min_required_time /
        requirement_time_period

    println("$('='^65)\n")

    if result.can_meet_with_current_events
        println("✅ Eligible for citizenship application!")
        println("Forecasted eligible date: $(result.eligible_date)")
        println("\nYou can apply for citizenship on or after this date.")
    else
        println("📅 Forecasted eligible date: $(result.eligible_date)")
        println("\nAssuming continuous presence in Canada from the last calendar entry,")
        println("you will need $(result.days_needed) more days to meet the requirement")
        println("of $min_required_time days out of $requirement_time_period days ($min_required_time_pct%).")
    end

    println("\n$('='^65)")

    return nothing
end

"""
    is_eligible_on_date(
        pr_df::T,
        temp_df::T,
        check_date::D;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
    ) where {T<:DataFrames.AbstractDataFrame, D<:Dates.TimeType}

Check if citizenship requirements are met on a specific date.

Verifies that the check date is after the minimum PR contribution period and that 
the total accumulated days meet the minimum required time.

# Arguments
- `pr_df::AbstractDataFrame`: DataFrame containing permanent resident visit records
- `temp_df::AbstractDataFrame`: DataFrame containing temporary resident visit records
- `check_date::Date`: The date to check eligibility on
- `min_required_time::Int`: Minimum days required for citizenship (default: 1095)
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `max_temp_contribution::Int`: Maximum days from temporary residence that count (default: 365)

# Returns
`Bool`: `true` if eligible on the specified date, `false` otherwise
"""
function is_eligible_on_date(
        pr_df::T,
        temp_df::T,
        check_date::D;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
    ) where {T <: DataFrames.AbstractDataFrame, D <: Dates.TimeType}
    pr_date = get_pr_date(pr_df)

    # Check if the date is after the minimum PR contribution period
    min_pr_contribution = min_required_time - max_temp_contribution
    if check_date < pr_date + Dates.Day(min_pr_contribution)
        return false
    end

    total_days = calculate_days_at_date(
        pr_df,
        temp_df,
        check_date;
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
    )

    return total_days >= min_required_time
end

"""
    calculate_days_at_date(
        pr_df::T,
        temp_df::T,
        check_date::D;
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        return_details = false,
    ) where {T<:DataFrames.AbstractDataFrame, D<:Dates.TimeType}

Calculate the total number of days accumulated towards citizenship requirements at a specific date.

# Arguments
- `pr_df::AbstractDataFrame`: DataFrame containing permanent resident visit records
- `temp_df::AbstractDataFrame`: DataFrame containing temporary resident visit records
- `check_date::Date`: The date to calculate days at
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `max_temp_contribution::Int`: Maximum days from temporary residence that count (default: 365)
- `return_details::Bool`: If true, returns a named tuple with detailed breakdown (default: false)

# Returns
If `return_details=false`: Returns the total number of days (Float64)
If `return_details=true`: Returns a named tuple with:
- `total_days::Float64`: Total days accumulated
- `pr_days::Int`: Days as permanent resident
- `temp_days::Int`: Days as temporary resident
- `temp_days_counted::Float64`: Days from temporary residence that count (max 365)
- `filtered_pr_df::DataFrame`: Filtered PR presence DataFrame
- `filtered_temp_df::DataFrame`: Filtered temp presence DataFrame (empty if no temp records)
"""
function calculate_days_at_date(
        pr_df::T,
        temp_df::T,
        check_date::D;
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        return_details = false,
    ) where {T <: DataFrames.AbstractDataFrame, D <: Dates.TimeType}
    pr_date = get_pr_date(pr_df)

    filtered_pr_df =
        create_presence_df(pr_df) |>
        (
        df -> filter_presence_df(
            df,
            check_date;
            requirement_time_period = requirement_time_period,
        )
    )

    if nrow(temp_df) > 0
        filtered_temp_df =
            create_presence_df(temp_df) |>
            (
            df -> filter_presence_df(
                df,
                check_date - Dates.Day(requirement_time_period - 1),
                pr_date - Dates.Day(1),
            )
        )
        temp_days_in_canada = sum(filtered_temp_df.presence)
    else
        # Create empty DataFrame with correct schema
        filtered_temp_df = DataFrames.DataFrame(;
            date = Dates.Date[],
            presence = Bool[],
            pr_status = String[],
        )
        temp_days_in_canada = 0
    end

    pr_days_in_canada = sum(filtered_pr_df.presence)
    temp_days_count_in_canada = if temp_days_in_canada / 2 <= max_temp_contribution
        temp_days_in_canada / 2
    else
        max_temp_contribution
    end

    total_days = pr_days_in_canada + temp_days_count_in_canada

    if return_details
        return (
            total_days = total_days,
            pr_days = pr_days_in_canada,
            temp_days = temp_days_in_canada,
            temp_days_counted = temp_days_count_in_canada,
            filtered_pr_df = filtered_pr_df,
            filtered_temp_df = filtered_temp_df,
        )
    else
        return total_days
    end
end

"""
    check_time_requirement(
        pr_df::T,
        temp_df::T,
        application_date::D;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_df = true
    ) where {T<:DataFrames.AbstractDataFrame, D<:Dates.TimeType}

Check if the time in Canada requirements are met for citizenship on a specific application date.

Requires a DataFrame for visits as a Permanent Resident, and one for temporary residence 
(e.g., as visitor, TFW, etc.). Each day as a temporary resident counts for 0.5 days, up to 
a total of 365 days contributing to citizenship requirements (i.e., 730 days spent in Canada 
as a temporary visitor, requiring a minimum of 730 days as a permanent resident).

Prints detailed information about days accumulated as temporary and permanent resident, 
and whether the citizenship criteria are met.

# Arguments
- `pr_df::AbstractDataFrame`: DataFrame containing permanent resident visit records
- `temp_df::AbstractDataFrame`: DataFrame containing temporary resident visit records
- `application_date::Date`: The intended citizenship application date
- `min_required_time::Int`: Minimum days required for citizenship (default: 1095)
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `max_temp_contribution::Int`: Maximum days from temporary residence that count (default: 365)
- `print_df::Bool`: Whether to print the filtered presence DataFrame (default: true)

# Example
```julia
check_time_requirement(pr_df, temp_df, Date(2024, 12, 31))
```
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

    # Use the helper function to calculate days with detailed breakdown
    details = calculate_days_at_date(
        pr_df,
        temp_df,
        application_date;
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        return_details = true,
    )

    total_filtered_df = vcat(details.filtered_temp_df, details.filtered_pr_df)
    if print_df
        println(total_filtered_df)
    end

    pr_total_days = nrow(details.filtered_pr_df)
    pr_days_in_canada_pct = @sprintf "%.1f" 100 * details.pr_days /
        pr_total_days

    # Use the helper function to check eligibility
    meet_criteria = is_eligible_on_date(
        pr_df,
        temp_df,
        application_date;
        min_required_time = min_required_time,
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
    )

    min_required_time_pct = @sprintf "%.1f" 100 * min_required_time /
        requirement_time_period

    icon = meet_criteria ? "✅" : "❌"

    println("$('='^65)\n")
    println("$icon Meet criteria: $meet_criteria $icon")
    println("Been in Canada:")
    println(
        "\t- as a temporary resident for $(details.temp_days) days, which count for $(details.temp_days_counted) days"
    )
    println(
        "\t- as a PR for $(details.pr_days) out of $pr_total_days days ($pr_days_in_canada_pct%)"
    )
    println("\nThis totals $(details.total_days) days in Canada")
    println(
        "Needed at least $min_required_time days out of $requirement_time_period days ($min_required_time_pct%)"
    )

    return nothing
end

"""
    get_pr_date(pr_df)

Extract the permanent resident date from a PR DataFrame.

# Arguments
- `pr_df::AbstractDataFrame`: DataFrame containing permanent resident visit records

# Returns
`Date`: The start date of the first entry in the PR DataFrame
"""
function get_pr_date(pr_df)
    return Dates.Date(pr_df.start_datetime[begin])
end

"""
    check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time = 1095,
        max_temp_contribution = 365,
    )

Validate that the application date is not before the earliest eligible application date.

The earliest eligible date is calculated as the PR date plus the minimum PR contribution 
period (min_required_time - max_temp_contribution).

# Arguments
- `application_date::Date`: The intended citizenship application date
- `pr_date::Date`: The date permanent residency was obtained
- `min_required_time::Int`: Minimum days required for citizenship (default: 1095)
- `max_temp_contribution::Int`: Maximum days from temporary residence that count (default: 365)

# Throws
`ErrorException`: If the application date is before the earliest eligible application date
"""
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

"""
    check_time_requirement(
        df::T;
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = false,
        print_df = true,
    ) where {T<:DataFrames.AbstractDataFrame}

Check if the time in Canada requirements are met for a single residency status.

This is a simplified version for checking requirements when only one DataFrame is available 
(either PR or temporary residence, but not both). Prints detailed information about days 
accumulated and whether the criteria are met.

# Arguments
- `df::AbstractDataFrame`: DataFrame containing visit records
- `min_required_time::Int`: Minimum days required (default: 730)
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `planning_mode::Bool`: If `true`, uses the last date in the DataFrame; if `false`, 
  uses today's date or the most recent visit end date (default: false)
- `print_df::Bool`: Whether to print the filtered presence DataFrame (default: true)

# Example
```julia
check_time_requirement(pr_df; min_required_time = 730, planning_mode = false)
```
"""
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

"""
    filter_presence_df(
        presence_df::T,
        original_df::T;
        requirement_time_period = 5 * 365,
        planning_mode = false,
    ) where {T<:DataFrames.AbstractDataFrame}

Filter a presence DataFrame to the relevant time period based on planning mode.

Determines the end date based on planning mode (either the last date in the DataFrame 
or the current/most recent visit end date), then filters the presence DataFrame to the 
requirement time period.

# Arguments
- `presence_df::AbstractDataFrame`: DataFrame with daily presence records
- `original_df::AbstractDataFrame`: Original DataFrame with visit records
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `planning_mode::Bool`: If `true`, uses the last date in the DataFrame; if `false`, 
  uses today's date or the most recent visit end date (default: false)

# Returns
`DataFrame`: Filtered presence DataFrame covering the requirement time period
"""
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

"""
    filter_presence_df(
        df::T,
        end_date;
        requirement_time_period = 5 * 365,
    ) where {T<:DataFrames.AbstractDataFrame}

Filter a presence DataFrame to the requirement time period ending on a specific date.

Calculates the start date based on the requirement time period and filters the DataFrame 
to include only dates within the [start_date, end_date] range.

# Arguments
- `df::AbstractDataFrame`: DataFrame with daily presence records
- `end_date::Date`: The end date of the period to filter to
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)

# Returns
`DataFrame`: Filtered presence DataFrame covering the requirement time period
"""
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

"""
    filter_presence_df(
        df::T,
        start_date,
        end_date,
    ) where {T<:DataFrames.AbstractDataFrame}

Filter a presence DataFrame to a specific date range and fill in missing dates.

Filters the DataFrame to include only dates within [start_date, end_date], then adds 
entries for any missing dates in the range with `presence = false`.

# Arguments
- `df::AbstractDataFrame`: DataFrame with daily presence records
- `start_date::Date`: The start date of the period
- `end_date::Date`: The end date of the period

# Returns
`DataFrame`: Filtered and filled presence DataFrame with all dates in the range
"""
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

"""
    create_presence_df(df::T) where {T<:DataFrames.AbstractDataFrame}

Create a daily presence DataFrame from a visit records DataFrame.

Expands each visit record (with start_datetime and end_datetime) into individual daily 
entries, creating a DataFrame with one row per day present in Canada.

# Arguments
- `df::AbstractDataFrame`: DataFrame containing visit records with `start_datetime`, 
  `end_datetime`, and `pr_status` columns

# Returns
`DataFrame`: A DataFrame with columns:
- `date::Date`: Each individual date during visits
- `presence::Bool`: Always `true` (indicating presence in Canada)
- `pr_status::String`: The PR status from the input DataFrame
"""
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

"""
    calculate_end_date(last_exit_date)

Calculate the effective end date for analysis, using the earlier of today or the last exit date.

# Arguments
- `last_exit_date::Date`: The last exit date from Canada

# Returns
`Date`: Today's date if before the last exit date, otherwise the last exit date
"""
function calculate_end_date(last_exit_date)
    today = Dates.today()
    if today < last_exit_date
        return today
    end
    return last_exit_date
end

"""
    calculate_start_date(
        entry_date, end_date; requirement_time_period = 5 * 365
    )

Calculate the start date for the requirement time period.

Returns the later of the entry date or (end_date - requirement_time_period + 1 day).

# Arguments
- `entry_date::Date`: The first entry date in the data
- `end_date::Date`: The end date of the analysis period
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)

# Returns
`Date`: The calculated start date for the requirement period
"""
function calculate_start_date(
        entry_date, end_date; requirement_time_period = 5 * 365
    )
    if end_date - Dates.Day(requirement_time_period) > entry_date
        return end_date - Dates.Day(requirement_time_period) + Dates.Day(1)
    end
    return entry_date
end

"""
    get_pr_status(df::T) where {T<:DataFrames.AbstractDataFrame}

Extract the PR status from a DataFrame, ensuring all rows have the same status.

# Arguments
- `df::AbstractDataFrame`: DataFrame with a `pr_status` column

# Returns
`String`: The PR status value (e.g., "post_pr" or "pre_pr")

# Throws
`AssertionError`: If the DataFrame contains multiple different PR status values
"""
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
