using CSV
using .PRChecker: Event

"""
    outdir(args...)

Create a path to the output directory.
Defaults to "out" in the current working directory.
"""
outdir(args...) = joinpath("out", args...)

"""
    check_outdir(outdir)

Create the output directory if it doesn't exist.
"""
function check_outdir(outdir::T) where {T <: AbstractString}
    return if !isdir(outdir)
        mkpath(outdir)
    end
end

"""
    create_time_in_canada_csv(
        events::Vector{Event}; dir = outdir()
    )

Run the PR checker and write the results to a CSV file.
"""
function create_time_in_canada_csv(
        events::Vector{Event}; dir = outdir()
    )
    check_outdir(dir)

    rows = map(
        e -> (
            start_datetime = e.start_datetime,
            end_datetime = e.end_datetime,
            entry_port = e.entry_port,
            exit_port = e.exit_port,
            duration_days = e.duration_days,
            pr_status = string(e.pr_status),
            notes = e.notes,
            end_date_estimated = e.end_date_estimated,
        ), events
    )

    return CSV.write(joinpath(dir, "time-in-canada.csv"), rows)
end

export outdir, create_time_in_canada_csv
