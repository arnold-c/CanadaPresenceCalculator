module PRChecker

include("event_details.jl")

include("checker.jl")
export create_time_in_canada_df, create_time_in_canada_csv

outdir(args...) = projectdir("out", args...)
export outdir

end
