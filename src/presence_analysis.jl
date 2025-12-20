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

    if DataFrames.nrow(past_visits) > 0
        return Dates.Date(past_visits.end_datetime[end])
    else
        # All visits are in the future, return the earliest end_datetime
        return Dates.Date(df.end_datetime[1])
    end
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

export create_presence_df, filter_presence_df
