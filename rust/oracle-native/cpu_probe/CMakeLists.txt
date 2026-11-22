cmake_minimum_required(VERSION 3.20)
project(triton_arm_cpu_probe LANGUAGES CXX)

# The added characterization target links the unchanged pinned Triton build.

if(NOT DEFINED TRITON_SOURCE OR NOT DEFINED TRITON_BUILD OR NOT DEFINED TRITON_CAPSTONE_INCLUDE)
    message(FATAL_ERROR "Set TRITON_SOURCE, TRITON_BUILD, and TRITON_CAPSTONE_INCLUDE.")
endif()

add_executable(cpu_probe main.cpp)
target_compile_features(cpu_probe PRIVATE cxx_std_17)
target_include_directories(cpu_probe PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}"
)
target_link_libraries(cpu_probe PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_custom_command(TARGET cpu_probe POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:cpu_probe>/triton.dll"
)

find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
Python3_add_library(_arm_operand_oracle MODULE operand_properties.cpp)
target_compile_features(_arm_operand_oracle PRIVATE cxx_std_17)
target_include_directories(_arm_operand_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}"
)
target_link_libraries(_arm_operand_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
file(SHA256 "${TRITON_SOURCE}/src/libtriton/arch/arm/armOperandProperties.cpp" operand_source_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/armOperandProperties.hpp" operand_header_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/archEnums.hpp" operand_enums_hash)
target_compile_definitions(_arm_operand_oracle PRIVATE
    OPERAND_SOURCE_SHA256="${operand_source_hash}"
    OPERAND_HEADER_SHA256="${operand_header_hash}"
    OPERAND_ENUMS_SHA256="${operand_enums_hash}"
)
add_custom_command(TARGET _arm_operand_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_arm_operand_oracle>/triton.dll"
)

Python3_add_library(_symbolic_variable_oracle MODULE symbolic_variable.cpp)
target_compile_features(_symbolic_variable_oracle PRIVATE cxx_std_17)
target_include_directories(_symbolic_variable_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}"
)
target_link_libraries(_symbolic_variable_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
file(SHA256 "${TRITON_SOURCE}/src/libtriton/engines/symbolic/symbolicVariable.cpp" symbolic_variable_source_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/symbolicVariable.hpp" symbolic_variable_header_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/symbolicEnums.hpp" symbolic_variable_enums_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/cpuSize.hpp" symbolic_variable_cpu_size_hash)
target_compile_definitions(_symbolic_variable_oracle PRIVATE
    SYMBOLIC_VARIABLE_SOURCE_SHA256="${symbolic_variable_source_hash}"
    SYMBOLIC_VARIABLE_HEADER_SHA256="${symbolic_variable_header_hash}"
    SYMBOLIC_VARIABLE_ENUMS_SHA256="${symbolic_variable_enums_hash}"
    SYMBOLIC_VARIABLE_CPU_SIZE_SHA256="${symbolic_variable_cpu_size_hash}"
)
add_custom_command(TARGET _symbolic_variable_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_symbolic_variable_oracle>/triton.dll"
)

Python3_add_library(_modes_oracle MODULE modes.cpp)
target_compile_features(_modes_oracle PRIVATE cxx_std_17)
target_include_directories(_modes_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
)
target_link_libraries(_modes_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
file(SHA256 "${TRITON_SOURCE}/src/libtriton/modes/modes.cpp" modes_source_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/modes.hpp" modes_header_hash)
file(SHA256 "${TRITON_SOURCE}/src/libtriton/includes/triton/modesEnums.hpp" modes_enums_hash)
target_compile_definitions(_modes_oracle PRIVATE
    MODES_SOURCE_SHA256="${modes_source_hash}"
    MODES_HEADER_SHA256="${modes_header_hash}"
    MODES_ENUMS_SHA256="${modes_enums_hash}"
)
add_custom_command(TARGET _modes_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_modes_oracle>/triton.dll"
)

Python3_add_library(_architecture_values_oracle MODULE architecture_values.cpp)
target_compile_features(_architecture_values_oracle PRIVATE cxx_std_17)
target_include_directories(_architecture_values_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}"
)
target_link_libraries(_architecture_values_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
set(value_fingerprints "")
foreach(value_file arch/bitsVector.cpp arch/register.cpp arch/immediate.cpp utils/softfloat.cpp includes/triton/bitsVector.hpp includes/triton/register.hpp includes/triton/immediate.hpp includes/triton/softfloat.hpp includes/triton/archEnums.hpp includes/triton/armOperandProperties.hpp)
    file(SHA256 "${TRITON_SOURCE}/src/libtriton/${value_file}" value_hash)
    string(APPEND value_fingerprints "${value_file}=${value_hash}|")
endforeach()
target_compile_definitions(_architecture_values_oracle PRIVATE ARCHITECTURE_VALUES_FINGERPRINTS="${value_fingerprints}")
add_custom_command(TARGET _architecture_values_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_architecture_values_oracle>/triton.dll"
)

Python3_add_library(_concrete_cpu_oracle MODULE concrete_cpu.cpp)
target_compile_features(_concrete_cpu_oracle PRIVATE cxx_std_17)
target_include_directories(_concrete_cpu_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(_concrete_cpu_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
set(concrete_fingerprints "")
foreach(concrete_file arch/arm/aarch64/aarch64Cpu.cpp arch/arm/arm32/arm32Cpu.cpp arch/register.cpp arch/immediate.cpp arch/memoryAccess.cpp arch/instruction.cpp includes/triton/cpuInterface.hpp includes/triton/instruction.hpp includes/triton/memoryAccess.hpp)
    file(SHA256 "${TRITON_SOURCE}/src/libtriton/${concrete_file}" concrete_hash)
    string(APPEND concrete_fingerprints "${concrete_file}=${concrete_hash}|")
endforeach()
target_compile_definitions(_concrete_cpu_oracle PRIVATE CONCRETE_CPU_FINGERPRINTS="${concrete_fingerprints}")
add_custom_command(TARGET _concrete_cpu_oracle POST_BUILD
    COMMAND ${CMAKE_COMMAND} -E copy_if_different
        "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
        "$<TARGET_FILE_DIR:_concrete_cpu_oracle>/triton.dll")

