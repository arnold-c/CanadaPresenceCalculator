using PRChecker
using Test
using Aqua
using JET
using Dates

# Helper to create events
function create_test_event(start_dt, end_dt, status)
    duration = Dates.days(end_dt - start_dt) + 1.0
    if status == PrePR
        duration *= 0.5
    end
    return Event(
        start_dt,
        end_dt,
        "YYZ",
        "YYZ",
        duration,
        status,
        ""
    )
end

@testset "PRChecker.jl" begin
    @testset "Code quality (Aqua.jl)" begin
        Aqua.test_all(PRChecker)
    end
    @testset "Code linting (JET.jl)" begin
        JET.test_package(PRChecker; target_defined_modules = true)
    end

    @testset "forecast_eligible_date" begin
        # Test case 1: Already eligible with current events
        pr_events = [
            create_test_event(DateTime(2020, 1, 1), DateTime(2025, 12, 31), PostPR),
        ]
        temp_events = Event[]

        result = forecast_eligible_date(pr_events, temp_events; print_results = false)
        @test result.can_meet_with_current_events == true
        @test result.eligible_date >= Date(2020, 1, 1) + Day(730)

        # Test case 2: Not enough days, need to forecast
        pr_events_short = [
            create_test_event(DateTime(2024, 1, 1), DateTime(2024, 6, 30), PostPR),
        ]

        result2 = forecast_eligible_date(pr_events_short, temp_events; print_results = false)
        @test result2.can_meet_with_current_events == false
        @test result2.days_needed > 0
        @test result2.eligible_date > Date(2024, 6, 30)
    end

    @testset "Refactored check_time_requirement" begin
        pr_events = [
            create_test_event(DateTime(2020, 1, 1), DateTime(2025, 12, 31), PostPR),
        ]
        temp_events = Event[]

        # Should not throw an error
        @test check_time_requirement(pr_events, temp_events, Date(2025, 12, 19); print_details = false) === nothing
    end

    @testset "calculate_days_at_date helper" begin
        pr_events = [
            create_test_event(DateTime(2020, 1, 1), DateTime(2025, 12, 31), PostPR),
        ]
        temp_events = Event[]

        # Test with return_details=false
        total = PRChecker.calculate_days_at_date(
            pr_events, temp_events, Date(2025, 12, 19);
            return_details = false
        )
        @test total >= 1095
        @test isa(total, Float64)

        # Test with return_details=true
        details = PRChecker.calculate_days_at_date(
            pr_events, temp_events, Date(2025, 12, 19);
            return_details = true
        )
        @test details.total_days == total
        @test details.pr_days > 0
        @test details.temp_days == 0
        @test details.temp_days_counted == 0.0
        @test length(details.filtered_pr_list) > 0
        @test length(details.filtered_temp_list) == 0
    end

    @testset "is_eligible_on_date helper" begin
        pr_events = [
            create_test_event(DateTime(2020, 1, 1), DateTime(2025, 12, 31), PostPR),
        ]
        temp_events = Event[]

        # Should be eligible after enough time
        @test PRChecker.is_eligible_on_date(pr_events, temp_events, Date(2025, 12, 19)) == true

        # Should not be eligible too early
        @test PRChecker.is_eligible_on_date(pr_events, temp_events, Date(2020, 1, 1)) == false
    end
end
