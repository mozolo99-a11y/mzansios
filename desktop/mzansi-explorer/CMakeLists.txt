cmake_minimum_required(VERSION 3.24)
project(mzansi-explorer VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

include(CTest)

find_package(Qt6 6.10 REQUIRED COMPONENTS Core Gui Qml Quick)
find_package(KF6KIO 6.24 REQUIRED)
find_package(KF6Solid 6.24 REQUIRED)
find_package(KF6Baloo 6.24 REQUIRED)

add_executable(mzansi-explorer
    src/main.cpp
    src/explorerbackend.cpp
    src/explorerbackend.hpp
    src/themeimageprovider.cpp
    src/themeimageprovider.hpp
    resources.qrc
)
target_compile_features(mzansi-explorer PRIVATE cxx_std_20)
target_link_libraries(mzansi-explorer
    PRIVATE
        Qt6::Core
        Qt6::Gui
        Qt6::Qml
        Qt6::Quick
        KF6::KIOCore
        KF6::KIOGui
        KF6::KIOFileWidgets
        KF6::Solid
        KF6::Baloo
)

install(TARGETS mzansi-explorer RUNTIME DESTINATION bin)
install(FILES data/mzansi-explorer.desktop DESTINATION share/applications)

if(BUILD_TESTING)
    find_package(Qt6 6.10 REQUIRED COMPONENTS Test)
    add_executable(test_explorerbackend
        tests/test_explorerbackend.cpp
        src/explorerbackend.cpp
        src/explorerbackend.hpp
        resources.qrc
    )
    target_include_directories(test_explorerbackend PRIVATE src)
    target_link_libraries(test_explorerbackend
        PRIVATE
            Qt6::Core
            Qt6::Test
            KF6::KIOCore
            KF6::KIOGui
            KF6::KIOFileWidgets
            KF6::Solid
            KF6::Baloo
    )
    add_test(NAME mzansi_explorer_backend COMMAND test_explorerbackend)
endif()
