"""
    create_presence_list(events::Vector{Event})

Create a list of DailyPresence from a list of events.
"""
function create_presence_list(events::Vector{Event})
    presence_list = DailyPresence[]

    for event in events
        start_date = Dates.Date(event.start_datetime)
        end_date = Dates.Date(event.end_datetime)

        for d in start_date:Dates.Day(1):end_date
            push!(presence_list, DailyPresence(d, true, event.pr_status))
        end
    end

    sort!(presence_list, by = x -> x.date)
    unique!(x -> x.date, presence_list)

    return presence_list
end

"""
    filter_presence_list(
        presence_list::Vector{DailyPresence},
        original_events::Vector{Event};
        requirement_time_period = 5 * 365,
        planning_mode = false,
    )

Filter a presence list to the relevant time period based on planning mode.
"""
function filter_presence_list(
        presence_list::Vector{DailyPresence},
        original_events::Vector{Event};
        requirement_time_period = 5 * 365,
        planning_mode = false,
    )
    if planning_mode
        if isempty(presence_list)
            end_date = Dates.today()
        else
            end_date = presence_list[end].date
        end
    else
        end_date = find_current_or_most_recent_end_date(original_events)
    end

    return filter_presence_list(
        presence_list,
        end_date;
        requirement_time_period = requirement_time_period,
    )
end

"""
    filter_presence_list(
        presence_list::Vector{DailyPresence},
        end_date::Date;
        requirement_time_period = 5 * 365,
    )

Filter a presence list to the requirement time period ending on a specific date.
"""
function filter_presence_list(
        presence_list::Vector{DailyPresence},
        end_date::Dates.Date;
        requirement_time_period = 5 * 365,
    )
    if isempty(presence_list)
        # If empty, we still need to return the range with presence=false?
        # But we don't know the start date if we don't have presence_list[1].
        # The original code used df.date[1].
        # If df is empty, df.date[1] would fail.
        # Assuming presence_list is not empty if we are calling this.
        return DailyPresence[]
    end

    start_date = calculate_start_date(
        presence_list[1].date,
        end_date;
        requirement_time_period = requirement_time_period,
    )

    return filter_presence_list(
        presence_list,
        start_date,
        end_date,
    )
end

"""
    filter_presence_list(
        presence_list::Vector{DailyPresence},
        start_date::Date,
        end_date::Date,
    )

Filter a presence list to a specific date range and fill in missing dates.
"""
function filter_presence_list(
        presence_list::Vector{DailyPresence},
        start_date::Dates.Date,
        end_date::Dates.Date,
    )
    # Filter existing presence
    filtered = filter(p -> start_date <= p.date <= end_date, presence_list)

    # Determine PR status (assuming uniform status as per original code)
    pr_status = isempty(presence_list) ? PostPR : presence_list[1].pr_status

    present_dates = Set(p.date for p in filtered)

    final_list = DailyPresence[]

    for d in start_date:Dates.Day(1):end_date
        if d in present_dates
            # We need to find the actual entry to preserve properties if any (though here just date/presence/status)
            # Since we have the set, we can just find it in filtered.
            # Optimization: filtered is sorted.
            idx = findfirst(p -> p.date == d, filtered)
            if !isnothing(idx)
                push!(final_list, filtered[idx])
            end
        else
            push!(final_list, DailyPresence(d, false, pr_status))
        end
    end

    return final_list
end

"""
    calculate_end_date(last_exit_date)

Calculate the effective end date for analysis.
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
"""
function calculate_start_date(
        entry_date, end_date; requirement_time_period = 5 * 365
    )
    if end_date - Dates.Day(requirement_time_period) > entry_date
        return end_date - Dates.Day(requirement_time_period) + Dates.Day(1)
    end
    return entry_date
end

export create_presence_list, filter_presence_list
