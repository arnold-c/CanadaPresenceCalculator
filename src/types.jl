using Dates

@enum PRStatus begin
    PrePR
    PostPR
end

struct Event
    start_datetime::DateTime
    end_datetime::DateTime
    entry_port::String
    exit_port::String
    duration_days::Float64
    pr_status::PRStatus
    notes::String
    end_date_estimated::Bool
end

struct DailyPresence
    date::Date
    presence::Bool
    pr_status::PRStatus
end

export Event, PRStatus, PrePR, PostPR, DailyPresence
