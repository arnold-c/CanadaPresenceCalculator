using Dates
using Printf
using .PRChecker: Event, DailyPresence, PRStatus, PostPR, PrePR

"""
    check_time_requirement(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        application_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_details = true
    )

Check if the time in Canada requirements are met for citizenship on a specific application date.
"""
function check_time_requirement(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        application_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        print_details = true
    )
    pr_date = get_pr_date(pr_events)

    check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time,
        max_temp_contribution,
    )

    details = calculate_days_at_date(
        pr_events,
        temp_events,
        application_date;
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        return_details = true,
    )

    pr_total_days = length(details.filtered_pr_list)
    pr_days_in_canada = details.pr_days

    pr_days_in_canada_pct = if pr_total_days > 0
        Printf.@sprintf "%.1f" 100 * pr_days_in_canada / pr_total_days
    else
        "0.0"
    end

    meet_criteria = is_eligible_on_date(
        pr_events,
        temp_events,
        application_date;
        min_required_time = min_required_time,
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
    )

    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time / requirement_time_period

    icon = meet_criteria ? "✅" : "❌"

	println("="^60)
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
        events::Vector{Event};
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = false,
        print_details = true,
    )

Check if the time in Canada requirements are met for a single residency status.
"""
function check_time_requirement(
        events::Vector{Event};
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = false,
        print_details = true,
    )
    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time / requirement_time_period

    presence_list = create_presence_list(events)
    filtered_list = filter_presence_list(
        presence_list,
        events;
        requirement_time_period = requirement_time_period,
        planning_mode = planning_mode,
    )

    days_in_canada = count(p -> p.presence, filtered_list)
    total_days = length(filtered_list)

    days_in_canada_pct = if total_days > 0
        Printf.@sprintf "%.1f" 100 * days_in_canada / total_days
    else
        "0.0"
    end

    meet_criteria = days_in_canada >= min_required_time

    icon = meet_criteria ? "✅" : "❌"

	println("="^60)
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
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        check_date::Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
    )

Check if citizenship requirements are met on a specific date.
"""
function is_eligible_on_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        check_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
    )
    pr_date = get_pr_date(pr_events)

    # Check if the date is after the minimum PR contribution period
    min_pr_contribution = min_required_time - max_temp_contribution
    if check_date < pr_date + Dates.Day(min_pr_contribution)
        return false
    end

    total_days = calculate_days_at_date(
        pr_events,
        temp_events,
        check_date;
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
    )

    return total_days >= min_required_time
end

"""
    calculate_days_at_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        check_date::Date;
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        return_details = false,
        planning_mode = false,
    )

Calculate the total number of days accumulated towards citizenship requirements at a specific date.
"""
function calculate_days_at_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        check_date::Dates.Date;
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        return_details = false,
        planning_mode = false,
    )
    pr_date = get_pr_date(pr_events)

    # Determine the effective end date based on planning_mode
    effective_end_date = if planning_mode
        check_date
    else
        # Use the current or most recent trip end date
        all_events = vcat(pr_events, temp_events)
        current_or_recent_end = find_current_or_most_recent_end_date(all_events)
        min(check_date, current_or_recent_end)
    end

    filtered_pr_list = create_presence_list(pr_events)
    filtered_pr_list = filter_presence_list(
        filtered_pr_list,
        effective_end_date;
        requirement_time_period = requirement_time_period,
    )

    if !isempty(temp_events)
        filtered_temp_list = create_presence_list(temp_events)
        filtered_temp_list = filter_presence_list(
            filtered_temp_list,
            effective_end_date - Dates.Day(requirement_time_period - 1),
            pr_date - Dates.Day(1),
        )
        temp_days_in_canada = count(p -> p.presence, filtered_temp_list)
    else
        filtered_temp_list = DailyPresence[]
        temp_days_in_canada = 0
    end

    pr_days_in_canada = count(p -> p.presence, filtered_pr_list)

    temp_days_count_in_canada = if temp_days_in_canada / 2 <= max_temp_contribution
        temp_days_in_canada / 2
    else
        Float64(max_temp_contribution)
    end

    total_days = pr_days_in_canada + temp_days_count_in_canada

    if return_details
        return (
            total_days = total_days,
            pr_days = pr_days_in_canada,
            temp_days = temp_days_in_canada,
            temp_days_counted = temp_days_count_in_canada,
            filtered_pr_list = filtered_pr_list,
            filtered_temp_list = filtered_temp_list,
        )
    else
        return total_days
    end
end

"""
    get_pr_date(pr_events)

Extract the permanent resident date from a PR event list.
"""
function get_pr_date(pr_events::Vector{Event})
    if isempty(pr_events)
        error("No PR events found")
    end
    # Assuming events are not sorted, find the minimum start date
    return minimum(e -> Dates.Date(e.start_datetime), pr_events)
end

"""
    check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time = 1095,
        max_temp_contribution = 365,
    )

Validate that the application date is not before the earliest eligible application date.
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
