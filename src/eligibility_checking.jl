using Dates
using Printf
using .PRChecker: Event, DailyPresence, PRStatus, PostPR, PrePR

export check_citizenship_time_requirement,
    check_pr_time_requirement

function check_citizenship_time_requirement(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        application_date::String;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        planning_mode = false,
    )
    return check_citizenship_time_requirement(
        pr_events,
        temp_events,
        Dates.Date(application_date);
        min_required_time = min_required_time,
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        planning_mode = planning_mode
    )
end

"""
    check_citizenship_time_requirement(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        application_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        planning_mode = false,
    )

Check if the time in Canada requirements are met for citizenship on a specific application date.
"""
function check_citizenship_time_requirement(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        application_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        planning_mode = false,
    )
    pr_date = get_pr_date(pr_events)

    check_citizenship_application_date(
        application_date,
        pr_date,
        min_required_time,
        max_temp_contribution,
    )

    stats = citizenship_stats_on_date(
        pr_events,
        temp_events,
        application_date;
        min_required_time = min_required_time,
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        planning_mode = planning_mode,
    )

    icon = stats.meets ? "✅" : "❌"

    println("="^60)
    println("Citizenship check")
    println("$icon Meet criteria: $(stats.meets) $icon")
    println("Been in Canada:")
    println(
        "\t- as a temporary resident for $(stats.temp_days) days, which count for $(stats.temp_days_counted) days"
    )
    println(
        "\t  temp window: $(stats.temp_window_start_date) to $(stats.temp_window_end_date)"
    )
    println(
        "\t- as a PR for $(stats.pr_days) out of $(stats.pr_total_days) days ($(stats.pr_days_pct)%)"
    )
    println("\t  window: $(stats.window_start_date) ($(stats.window_start_label)) to $application_date (application date)")
    println("\nThis totals $(stats.total_days) days in Canada")
    println(
        "Needed at least $min_required_time days out of $requirement_time_period days ($(stats.min_required_time_pct)%)"
    )

    if !stats.meets
        forecast_eligible_date(
            pr_events,
            temp_events;
            min_required_time = min_required_time,
            requirement_time_period = requirement_time_period,
            max_temp_contribution = max_temp_contribution,
            planning_mode = planning_mode,
            force_forecast_message = true,
            print_results = true,
        )
    end

    return nothing
end

"""
    citizenship_stats_on_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        check_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        planning_mode = false,
    )

Calculate citizenship eligibility stats on a specific date.
"""
function citizenship_stats_on_date(
        pr_events::Vector{Event},
        temp_events::Vector{Event},
        check_date::Dates.Date;
        min_required_time = 1095,
        requirement_time_period = 5 * 365,
        max_temp_contribution = 365,
        planning_mode = false,
    )
    pr_date = get_pr_date(pr_events)
    min_pr_contribution = min_required_time - max_temp_contribution
    earliest_application_date = pr_date + Dates.Day(min_pr_contribution)

    all_events = vcat(pr_events, temp_events)
    effective_end_date = if planning_mode
        check_date
    else
        current_or_recent_end = find_current_or_most_recent_end_date(all_events)
        min(check_date, current_or_recent_end)
    end
    window_start_date = calculate_start_date(
        pr_date,
        effective_end_date;
        requirement_time_period = requirement_time_period,
    )
    window_start_label = window_start_date == pr_date ? "PR entry date" : "rolling window start"

    temp_window_start_date = effective_end_date - Dates.Day(requirement_time_period - 1)
    temp_window_end_date = pr_date - Dates.Day(1)

    details = calculate_days_at_date(
        pr_events,
        temp_events,
        check_date;
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        return_details = true,
        planning_mode = planning_mode,
    )

    pr_total_days = length(details.filtered_pr_list)
    pr_days_in_canada_pct = if pr_total_days > 0
        Printf.@sprintf "%.1f" 100 * details.pr_days / pr_total_days
    else
        "0.0"
    end

    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time / requirement_time_period

    meets_criteria = check_date >= earliest_application_date && details.total_days >= min_required_time

    return (
        meets = meets_criteria,
        total_days = details.total_days,
        pr_days = details.pr_days,
        temp_days = details.temp_days,
        temp_days_counted = details.temp_days_counted,
        pr_total_days = pr_total_days,
        pr_days_pct = pr_days_in_canada_pct,
        earliest_application_date = earliest_application_date,
        min_required_time_pct = min_required_time_pct,
        window_start_date = window_start_date,
        window_start_label = window_start_label,
        temp_window_start_date = temp_window_start_date,
        temp_window_end_date = temp_window_end_date,
    )
end


"""
    check_pr_time_requirement(
        events::Vector{Event};
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = false,
    )

Check if the time in Canada requirements are met for a single residency status.
"""
function check_pr_time_requirement(
        events::Vector{Event};
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = false,
    )
    min_required_time_pct = Printf.@sprintf "%.1f" 100 * min_required_time / requirement_time_period

    presence_list = create_presence_list(events)
    post_pr_events = filter(e -> e.pr_status == PostPR, events)
    pr_start_date = if isempty(post_pr_events)
        nothing
    else
        minimum(e -> Dates.Date(e.start_datetime), post_pr_events)
    end
    if isnothing(pr_start_date)
        error("No PostPR events found to determine PR start date")
    end

    function end_date_for_mode()
        if planning_mode
            if isempty(presence_list)
                return Dates.today()
            end
            return presence_list[end].date
        end
        return min(Dates.today(), find_current_or_most_recent_end_date(events))
    end

    function filtered_list_for_end_date(end_date)
        period_start = end_date - Dates.Day(requirement_time_period - 1)
        start_date = max(pr_start_date, period_start)
        if start_date > end_date
            return DailyPresence[], start_date
        end
        return filter_presence_list(presence_list, start_date, end_date), start_date
    end

    end_date = end_date_for_mode()
    filtered_list, window_start_date = filtered_list_for_end_date(end_date)

    days_in_canada = count(p -> p.presence, filtered_list)
    total_days = length(filtered_list)

    days_in_canada_pct = if total_days > 0
        Printf.@sprintf "%.1f" 100 * days_in_canada / total_days
    else
        "0.0"
    end

    today = Dates.today()
    last_event_end_date = isempty(events) ? today : maximum(e -> Dates.Date(e.end_datetime), events)
    last_event_end_estimated = any(
        e -> Dates.Date(e.end_datetime) == last_event_end_date && e.end_date_estimated,
        events,
    )
    last_event_end_label = last_event_end_estimated ? " (estimated)" : ""

    function stats_on_date(check_date)
        date_filtered_list, start_date = filtered_list_for_end_date(check_date)
        days_at_date = count(p -> p.presence, date_filtered_list)
        total_days_at_date = length(date_filtered_list)
        pct_at_date = if total_days_at_date > 0
            Printf.@sprintf "%.1f" 100 * days_at_date / total_days_at_date
        else
            "0.0"
        end
        meets_criteria = days_at_date >= min_required_time
        icon = meets_criteria ? "✅" : "❌"
        start_label = start_date == pr_start_date ? "PR entry date" : "rolling window start"
        return (
            days = days_at_date,
            total_days = total_days_at_date,
            pct = pct_at_date,
            meets = meets_criteria,
            icon = icon,
            start_date = start_date,
            start_label = start_label,
        )
    end

    today_stats = stats_on_date(today)
    last_event_stats = stats_on_date(last_event_end_date)

    println("="^60)
    println(
        "PR Requirements: Need at least $min_required_time days out of $requirement_time_period days ($min_required_time_pct%)"
    )
    println("Window start: $window_start_date")
    println("\nEligibility checks:")
    println("\t- on $today (today): $(today_stats.icon) $(today_stats.meets) $(today_stats.icon)")
    println(
        "\t\t- $(today_stats.days) of $(today_stats.total_days) days " *
            "($(today_stats.pct)%)"
    )
    println(
        "\t\t- required $min_required_time days ($min_required_time_pct%)"
    )
    println(
        "\t\t- window start $(today_stats.start_date) ($(today_stats.start_label))"
    )
    if planning_mode
        println(
            "\t- on $last_event_end_date$last_event_end_label: " *
                "$(last_event_stats.icon) $(last_event_stats.meets) $(last_event_stats.icon)"
        )
        println(
            "\t\t- $(last_event_stats.days) of $(last_event_stats.total_days) days " *
                "($(last_event_stats.pct)%)"
        )
        println(
            "\t\t- required $min_required_time days ($min_required_time_pct%)"
        )
        println(
            "\t\t- window start $(last_event_stats.start_date) " *
                "($(last_event_stats.start_label))"
        )
    end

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
        planning_mode = false,
    )
    stats = citizenship_stats_on_date(
        pr_events,
        temp_events,
        check_date;
        min_required_time = min_required_time,
        requirement_time_period = requirement_time_period,
        max_temp_contribution = max_temp_contribution,
        planning_mode = planning_mode,
    )

    return stats.meets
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
