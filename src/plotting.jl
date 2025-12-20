"""
    theme_adjustments()

Create custom theme adjustments for Makie plots.

# Returns
A `Theme` object with custom font sizes and styling for axes and colorbars.
"""
function theme_adjustments()
    return Makie.Theme(;
        fontsize = 16,
        Axis = (;
            xlabelsize = 20,
            ylabelsize = 20,
            xlabelfont = :bold,
            ylabelfont = :bold,
        ),
        Colorbar = (;
            labelsize = 20,
            labelfont = :bold,
        ),
    )
end
custom_theme = merge(theme_adjustments(), Makie.theme_minimal())

Makie.set_theme!(
    custom_theme;
    fontsize = 16,
    linewidth = 4,
)

Makie.update_theme!(; size = (950, 550))
GLMakie.activate!(; float = true)

"""
    tracker_plot(
        df;
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = true,
        target_hline = false,
    )

Create a tracker plot visualizing time in Canada over a specified period.

This is a convenience method that processes the input DataFrame by creating a presence
DataFrame and filtering it before generating the plot.

# Arguments
- `df::AbstractDataFrame`: DataFrame containing visit records with datetime information
- `min_required_time::Int`: Minimum days required (default: 730)
- `requirement_time_period::Int`: Time period in days to consider (default: 5*365)
- `planning_mode::Bool`: If `true`, uses the last date in the DataFrame; if `false`,
  uses today's date or the most recent visit end date (default: true)
- `target_hline::Bool`: If `true`, adds a vertical line at the minimum required time (default: false)

# Returns
A Makie `Figure` object containing the tracker plot.

# Example
```julia
fig = tracker_plot(df; min_required_time = 730, planning_mode = false)
```
"""
function tracker_plot(
        df;
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = true,
        target_hline = false,
    )
    presence_df = create_presence_df(df)
    filtered_df = filter_presence_df(
        presence_df,
        df;
        requirement_time_period = requirement_time_period,
        planning_mode = planning_mode,
    )

    min_prop = min_required_time / requirement_time_period

    fig = tracker_plot(
        filtered_df,
        min_prop,
        min_required_time;
        target_hline = target_hline,
    )

    return fig
end

"""
    tracker_plot(
        df,
        min_prop,
        min_required_time;
        target_hline = false,
        min_color = :darkorange,
        min_alpha = 1.0,
        progress_color = :blue,
        progress_alpha = 0.5
    )

Create a tracker plot from a filtered presence DataFrame.

This is the core plotting function that generates a visualization showing cumulative days
in Canada over time, with a reference line indicating the minimum required proportion.

# Arguments
- `df::AbstractDataFrame`: Filtered presence DataFrame with `date` and `presence` columns
- `min_prop::Float64`: Minimum required proportion of time (min_required_time / requirement_time_period)
- `min_required_time::Int`: Minimum days required for the requirement
- `target_hline::Bool`: If `true`, adds a vertical line at the minimum required time (default: false)
- `min_color::Symbol`: Color for the minimum requirement line (default: :darkorange)
- `min_alpha::Float64`: Alpha transparency for the minimum requirement line (default: 1.0)
- `progress_color::Symbol`: Color for the progress band (default: :blue)
- `progress_alpha::Float64`: Alpha transparency for the progress band (default: 0.5)

# Returns
A Makie `Figure` object containing the tracker plot with:
- A band showing cumulative days in Canada (blue by default)
- A line showing the minimum required days trajectory (orange by default)
- Optional vertical line at the target threshold
"""
function tracker_plot(
        df,
        min_prop,
        min_required_time;
        target_hline = false,
        min_color = :darkorange,
        min_alpha = 1.0,
        progress_color = :blue,
        progress_alpha = 0.5
    )
    yticks = calculate_xticks(df.date)

    fig = Makie.Figure()
    ax = Makie.Axis(
        fig[1, 1];
        xlabel = "Days in Canada",
        ylabel = "Date",
        yticks = yticks
    )

    yaxes = collect(eachindex(df.date))

    Makie.band!(
        ax,
        yaxes,
        0,
        cumsum(df.presence);
        color = (progress_color, progress_alpha),
        direction = :y
    )


    Makie.lines!(
        ax,
        (1:DataFrames.nrow(df)) .* min_prop,
        yaxes;
        color = (min_color, min_alpha)
    )

    if target_hline
        Makie.vlines!(
            ax,
            min_required_time,
        )
    end

    return fig
end

"""
    calculate_xticks(plot_dates)

Calculate tick positions and labels for the y-axis based on dates.

Generates tick marks at the first occurrence of each unique month-year combination
in the date sequence, formatted as "Mon-YYYY" (e.g., "Jan-2023").

# Arguments
- `plot_dates::Vector{Date}`: Vector of dates to generate ticks from

# Returns
A tuple `(positions, labels)` where:
- `positions::Vector{Int}`: Indices of the first occurrence of each unique month-year
- `labels::Vector{String}`: Formatted date strings in "Mon-YYYY" format
"""
function calculate_xticks(plot_dates)
    dates = Dates.format.(plot_dates, "u-Y")
    unique_month_year = unique(dates)
    month_year_indices = map(
        x -> findfirst(==(x), dates), unique_month_year
    )

    return (month_year_indices, string.(unique_month_year))
end

export tracker_plot
