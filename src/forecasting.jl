using Dates
using Printf
using .PRChecker: Event

"""
    forecast_eligible_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event};
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_results = true,
        planning_mode = false,
    )

Forecast the first eligible date for citizenship application based on current calendar events.
"""
function forecast_eligible_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event};
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_results = true,
        force_forecast_message = false,
        planning_mode = false,
    )
    # Get the last event end date from the calendar based on planning_mode
    all_events = vcat(pr_events, temp_events)
    last_event_end = if planning_mode
        # In planning mode, use all events in the calendar
        last_pr_end = if !isempty(pr_events)
            maximum(e -> Dates.Date(e.end_datetime), pr_events)
        else
            Dates.Date(0)
        end

        last_temp_end = if !isempty(temp_events)
            maximum(e -> Dates.Date(e.end_datetime), temp_events)
        else
            Dates.Date(0)
        end

        max(last_pr_end, last_temp_end)
    else
        # In non-planning mode, use only events up to current or most recent trip
        find_current_or_most_recent_end_date(all_events)
    end

    stats_at_last_event = citizenship_stats_on_date(
        pr_events,
        temp_events,
        last_event_end;
        min_required_time = min_required_time,
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        planning_mode = planning_mode,
    )
    earliest_possible_date = stats_at_last_event.earliest_application_date

    # Try to find an eligible date within the existing calendar events
    # Start from the earliest possible date and check each day
    search_start = if planning_mode
        earliest_possible_date
    else
        max(earliest_possible_date, Dates.today())
    end
    search_end = last_event_end

    for candidate_date in search_start:Dates.Day(1):search_end
        if is_eligible_on_date(
                pr_events,
                temp_events,
                candidate_date;
                min_required_time = min_required_time,
                requirement_time_period = requirement_time_period,
                max_temp_contribution = max_temp_contribution,
                planning_mode = planning_mode,
            )
            result = (
                eligible_date = candidate_date,
                days_needed = 0,
                can_meet_with_current_events = true,
                force_forecast_message = force_forecast_message,
                planning_mode = planning_mode,
            )

            if print_results
                print_forecast_results(result, min_required_time, requirement_time_period)
            end

            return result
        end
    end

    # Calculate days accumulated up to the last event
    days_accumulated = stats_at_last_event.total_days

    days_still_needed = min_required_time - days_accumulated
    days_needed = max(0, ceil(Int, days_still_needed))

    if days_needed == 0
        forecasted_eligible_date = max(last_event_end, earliest_possible_date)

        result = (
            eligible_date = forecasted_eligible_date,
            days_needed = 0,
            can_meet_with_current_events = true,
            force_forecast_message = force_forecast_message,
            planning_mode = planning_mode,
        )

        if print_results
            print_forecast_results(result, min_required_time, requirement_time_period)
        end

        return result
    end

    # If we can't meet the requirements with existing events,
    # calculate when we would be eligible assuming continuous presence from last entry
    if print_results
        mode_description = planning_mode ? "all calendar entries" : "events up to current or most recent trip"
        println("⚠️  Cannot meet citizenship requirements with $mode_description.")
        println("Forecasting eligibility assuming continuous presence in Canada from last entry...")
    end

    # The eligible date is the last event end + days still needed
    forecasted_eligible_date = last_event_end + Dates.Day(days_needed)

    # Make sure it's not before the earliest possible date
    forecasted_eligible_date = max(forecasted_eligible_date, earliest_possible_date)

    result = (
        eligible_date = forecasted_eligible_date,
        days_needed = days_needed,
        can_meet_with_current_events = false,
        force_forecast_message = force_forecast_message,
        planning_mode = planning_mode,
    )

    if print_results
        print_forecast_results(result, min_required_time, requirement_time_period)
    end

    return result
end

"""
    print_forecast_results(result, min_required_time, requirement_time_period)

Print formatted forecast results to the console.
"""
function print_forecast_results(result, min_required_time, requirement_time_period)
    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time /
        requirement_time_period

    # Determine the mode description
    mode_description = if haskey(result, :planning_mode) && result.planning_mode
        "all calendar entries"
    else
        "events up to current or most recent trip"
    end

    println("="^60)

    if result.can_meet_with_current_events &&
            !(haskey(result, :force_forecast_message) && result.force_forecast_message)
        println("✅ Eligible for citizenship application!")
        println("Forecasted eligible date: $(result.eligible_date)")
        println("\nBased on $mode_description,")
        println("you can apply for citizenship on or after this date.")
    else
        println("📅 Forecasted eligible date: $(result.eligible_date)")
        println("\nBased on $mode_description,")
        println("assuming continuous presence in Canada from the last calendar entry,")
        println("you will need $(result.days_needed) more days to meet the requirement")
        println("of $min_required_time days out of $requirement_time_period days ($min_required_time_pct%).")
    end

    println("="^60)

    return nothing
end

export forecast_eligible_date, print_forecast_results
