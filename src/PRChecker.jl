module PRChecker

# Import all dependencies
using CSV: CSV
using Dates: Dates
using GLMakie: GLMakie
using HTTP: HTTP
using Makie: Makie
using Printf: Printf
using Try: Try

# Include all source files
include("types.jl")
include("calendar_parsing.jl")
include("event_processing.jl")
include("presence_analysis.jl")
include("eligibility_checking.jl")
include("forecasting.jl")
include("plotting.jl")
include("utilities.jl")

end
