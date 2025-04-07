module PRChecker

include("event_details.jl")

include("checker.jl")
export create_time_in_canada_df,
    create_time_in_canada_csv, check_time_requirement, create_presence_df,
    filter_presence_df

outdir(args...) = projectdir("out", args...)
export outdir

include("plot.jl")
export tracker_plot

end
