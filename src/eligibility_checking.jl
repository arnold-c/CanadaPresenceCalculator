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

    pr_total_days = DataFrames.nrow(details.filtered_pr_df)
    pr_days_in_canada_pct = Printf.@sprintf "%.1f" 100 * details.pr_days /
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

    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time /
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
    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time /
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
    total_days = DataFrames.nrow(filtered_df)
    days_in_canada_pct = Printf.@sprintf "%.1f" 100 * days_in_canada / total_days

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

    if DataFrames.nrow(temp_df) > 0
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

export check_time_requirement
