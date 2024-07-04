using PRChecker
using Test
using Aqua
using JET

@testset "PRChecker.jl" begin
    @testset "Code quality (Aqua.jl)" begin
        Aqua.test_all(PRChecker)
    end
    @testset "Code linting (JET.jl)" begin
        JET.test_package(PRChecker; target_defined_modules = true)
    end
    # Write your tests here.
end
