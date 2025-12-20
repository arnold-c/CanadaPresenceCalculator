"""
    outdir(args...)

Create a path to the output directory.
Uses DrWatson's `projectdir` function to create paths relative to the project root.
"""
outdir(args...) = DrWatson.projectdir("out", args...)

"""
    check_outdir()

Create the output directory if it doesn't exist.
"""
function check_outdir(outdir::T) where {T <: AbstractString}
    return if !isdir(outdir)
        mkpath(outdir)
    end
end

"""
    create_time_in_canada_csv(
        df::T; outdir = outdir()
    ) where {T<:DataFrames.AbstractDataFrame}

Run the PR checker and write the results to a CSV file.
"""
function create_time_in_canada_csv(
        df::T; dir = outdir()
    ) where {T <: DataFrames.AbstractDataFrame}
    check_outdir(dir)

    return CSV.write(joinpath(dir, "time-in-canada.csv"), df)
end

export outdir, create_time_in_canada_csv
