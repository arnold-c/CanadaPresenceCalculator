using GLMakie
using Dates: Dates

function theme_adjustments()
    return Theme(;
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
custom_theme = merge(theme_adjustments(), theme_minimal())

set_theme!(
    custom_theme;
    fontsize = 16,
    linewidth = 4,
)

update_theme!(; size = (950, 550))
GLMakie.activate!(; float = true)

function tracker_plot(
        df;
        min_required_time = 730,
        requirement_time_period = 5 * 365,
        planning_mode = true,
        target_hline = false,
    )
    filtered_df =
        create_presence_df(df) |>
        (
        df -> filter_presence_df(
            df;
            requirement_time_period = requirement_time_period,
            planning_mode = planning_mode,
        )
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
    xticks = calculate_xticks(df.date)

    fig = Figure()
    ax = Axis(
        fig[1, 1];
        xlabel = "Date",
        ylabel = "Days in Canada",
        xticks = xticks
    )

    xaxes = collect(eachindex(df.date))

    band!(
        ax,
        xaxes,
        0,
        cumsum(df.presence);
        color = (progress_color, progress_alpha)
    )


    lines!(
        ax,
        xaxes,
        (1:nrow(df)) .* min_prop;
        color = (min_color, min_alpha)
    )

    if target_hline
        hlines!(
            ax,
            min_required_time,
        )
    end

    return fig
end

function calculate_xticks(plot_dates)
    dates = Dates.format.(plot_dates, "u-Y")
    unique_month_year = unique(dates)
    month_year_indices = map(
        x -> findfirst(==(x), dates), unique_month_year
    )

    return (month_year_indices, string.(unique_month_year))
end
