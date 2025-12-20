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
    last_temp_end = if DataFrames.nrow(temp_df) > 0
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
    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time /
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

export forecast_eligible_date
