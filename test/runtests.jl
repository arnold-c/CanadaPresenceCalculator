using PRChecker
using Test
using Aqua
using JET
using DataFrames
using Dates

@testset "PRChecker.jl" begin
    @testset "Code quality (Aqua.jl)" begin
        Aqua.test_all(PRChecker)
    end
    @testset "Code linting (JET.jl)" begin
        JET.test_package(PRChecker; target_defined_modules = true)
    end

    @testset "forecast_eligible_date" begin
        # Test case 1: Already eligible with current events
        pr_df = DataFrame(
            start_datetime = [DateTime(2020, 1, 1)],
            end_datetime = [DateTime(2025, 12, 31)],
            entry_port = ["YYZ"],
            exit_port = ["YYZ"],
            duration_days = [2191.0],
            pr_status = ["post_pr"],
            notes = [""],
        )

        temp_df = DataFrame(
            start_datetime = DateTime[],
            end_datetime = DateTime[],
            entry_port = String[],
            exit_port = String[],
            duration_days = Float64[],
            pr_status = String[],
            notes = String[],
        )

        result = forecast_eligible_date(pr_df, temp_df; print_results = false)
        @test result.can_meet_with_current_events == true
        @test result.eligible_date >= Date(2020, 1, 1) + Day(730)

        # Test case 2: Not enough days, need to forecast
        pr_df_short = DataFrame(
            start_datetime = [DateTime(2024, 1, 1)],
            end_datetime = [DateTime(2024, 6, 30)],
            entry_port = ["YYZ"],
            exit_port = ["YYZ"],
            duration_days = [182.0],
            pr_status = ["post_pr"],
            notes = [""],
        )

        result2 = forecast_eligible_date(pr_df_short, temp_df; print_results = false)
        @test result2.can_meet_with_current_events == false
        @test result2.days_needed > 0
        @test result2.eligible_date > Date(2024, 6, 30)
    end

    @testset "Refactored check_time_requirement" begin
        pr_df = DataFrame(
            start_datetime = [DateTime(2020, 1, 1)],
            end_datetime = [DateTime(2025, 12, 31)],
            entry_port = ["YYZ"],
            exit_port = ["YYZ"],
            duration_days = [2191.0],
            pr_status = ["post_pr"],
            notes = [""],
        )

        temp_df = DataFrame(
            start_datetime = DateTime[],
            end_datetime = DateTime[],
            entry_port = String[],
            exit_port = String[],
            duration_days = Float64[],
            pr_status = String[],
            notes = String[],
        )

        # Should not throw an error
        @test check_time_requirement(pr_df, temp_df, Date(2025, 12, 19); print_df = false) === nothing
    end

    @testset "calculate_days_at_date helper" begin
        pr_df = DataFrame(
            start_datetime = [DateTime(2020, 1, 1)],
            end_datetime = [DateTime(2025, 12, 31)],
            entry_port = ["YYZ"],
            exit_port = ["YYZ"],
            duration_days = [2191.0],
            pr_status = ["post_pr"],
            notes = [""],
        )

        temp_df = DataFrame(
            start_datetime = DateTime[],
            end_datetime = DateTime[],
            entry_port = String[],
            exit_port = String[],
            duration_days = Float64[],
            pr_status = String[],
            notes = String[],
        )

        # Test with return_details=false
        total = PRChecker.calculate_days_at_date(
            pr_df, temp_df, Date(2025, 12, 19);
            return_details = false
        )
        @test total >= 1095
        @test isa(total, Float64)

        # Test with return_details=true
        details = PRChecker.calculate_days_at_date(
            pr_df, temp_df, Date(2025, 12, 19);
            return_details = true
        )
        @test details.total_days == total
        @test details.pr_days > 0
        @test details.temp_days == 0
        @test details.temp_days_counted == 0.0
        @test nrow(details.filtered_pr_df) > 0
        @test nrow(details.filtered_temp_df) == 0
    end

    @testset "is_eligible_on_date helper" begin
        pr_df = DataFrame(
            start_datetime = [DateTime(2020, 1, 1)],
            end_datetime = [DateTime(2025, 12, 31)],
            entry_port = ["YYZ"],
            exit_port = ["YYZ"],
            duration_days = [2191.0],
            pr_status = ["post_pr"],
            notes = [""],
        )

        temp_df = DataFrame(
            start_datetime = DateTime[],
            end_datetime = DateTime[],
            entry_port = String[],
            exit_port = String[],
            duration_days = Float64[],
            pr_status = String[],
            notes = String[],
        )

        # Should be eligible after enough time
        @test PRChecker.is_eligible_on_date(pr_df, temp_df, Date(2025, 12, 19)) == true

        # Should not be eligible too early
        @test PRChecker.is_eligible_on_date(pr_df, temp_df, Date(2020, 1, 1)) == false
    end
end
