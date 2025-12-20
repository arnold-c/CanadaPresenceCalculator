using Dates
using Makie
using GLMakie
using .PRChecker: Event, DailyPresence

"""
    theme_adjustments()

Create custom theme adjustments for Makie plots.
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
        events::Vector{Event};
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = true,
        target_hline = false,
    )

Create a tracker plot visualizing time in Canada over a specified period.
"""
function tracker_plot(
        events::Vector{Event};
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = true,
        target_hline = false,
    )
    presence_list = create_presence_list(events)
    filtered_list = filter_presence_list(
        presence_list,
        events;
        requirement_time_period = requirement_time_period,
        planning_mode = planning_mode,
    )

    min_prop = min_required_time / requirement_time_period

    fig = tracker_plot(
        filtered_list,
        min_prop,
        min_required_time;
        target_hline = target_hline,
    )

    return fig
end

"""
    tracker_plot(
        presence_list::Vector{DailyPresence},
        min_prop,
        min_required_time;
        target_hline = false,
        min_color = :darkorange,
        min_alpha = 1.0,
        progress_color = :blue,
        progress_alpha = 0.5
    )

Create a tracker plot from a filtered presence list.
"""
function tracker_plot(
        presence_list::Vector{DailyPresence},
        min_prop,
        min_required_time;
        target_hline = false,
        min_color = :darkorange,
        min_alpha = 1.0,
        progress_color = :blue,
        progress_alpha = 0.5
    )
    dates = [p.date for p in presence_list]
    presence = [p.presence for p in presence_list]

    yticks = calculate_xticks(dates)

    fig = Makie.Figure()
    ax = Makie.Axis(
        fig[1, 1];
        xlabel = "Days in Canada",
        ylabel = "Date",
        yticks = yticks
    )

    yaxes = collect(eachindex(dates))

    Makie.band!(
        ax,
        yaxes,
        0,
        cumsum(presence);
        color = (progress_color, progress_alpha),
        direction = :y
    )


    Makie.lines!(
        ax,
        (1:length(dates)) .* min_prop,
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
