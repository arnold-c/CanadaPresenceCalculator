module PRChecker

include("event_details.jl")

include("checker.jl")
export run_checker

outdir(args...) = projectdir("out", args...)
export outdir

end
