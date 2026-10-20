@echo off
chcp 936 >nul
title 暂停喵 · 调试启动器
cd /d "%~dp0"

set "EXE=target\release\zanting-miao.exe"
set "DEP=target\release\喵干活的依赖"

if not exist "%EXE%" (
    echo.
    echo   找不到 %EXE%
    echo   先跑一次：cargo build --release
    echo.
    pause
    exit /b 1
)

:MENU
cls
echo.
echo   ============================================
echo      暂停喵 · 调试启动器
echo   ============================================
echo.
echo     1.  主界面（正常启动）
echo     2.  插件管理
echo     3.  文件选择器
echo     4.  导出结果（成功态示例）
echo     5.  关于本喵
echo     6.  新建项目
echo     7.  信息采集（首次询问）
echo     8.  全部子窗口（ZT_SHOW=all）
echo.
echo     9.  浅色主题启动
echo    10.  打开日志目录
echo    11.  打开收纳目录
echo    12.  删掉「信息采集.ini」（下次启动重新问）
echo.
echo     0.  退出
echo.
set "SEL="
set /p "SEL=  选一个: "

if "%SEL%"=="0"  goto END
if "%SEL%"=="1"  goto P_MAIN
if "%SEL%"=="2"  goto P_PLUG
if "%SEL%"=="3"  goto P_PICK
if "%SEL%"=="4"  goto P_EXPO
if "%SEL%"=="5"  goto P_ABOUT
if "%SEL%"=="6"  goto P_NEW
if "%SEL%"=="7"  goto P_COLL
if "%SEL%"=="8"  goto P_ALL
if "%SEL%"=="9"  goto P_LIGHT
if "%SEL%"=="10" goto D_LOG
if "%SEL%"=="11" goto D_DEP
if "%SEL%"=="12" goto CLEAN_INI
goto MENU

:P_MAIN
set "ZT_SHOW="
set "ZT_THEME="
goto RUN

:P_PLUG
set "ZT_SHOW=plugins"
goto RUN

:P_PICK
set "ZT_SHOW=picker"
goto RUN

:P_EXPO
set "ZT_SHOW=export"
goto RUN

:P_ABOUT
set "ZT_SHOW=about"
goto RUN

:P_NEW
set "ZT_SHOW=new"
goto RUN

:P_COLL
set "ZT_SHOW=collect"
goto RUN

:P_ALL
set "ZT_SHOW=all"
goto RUN

:P_LIGHT
set "ZT_SHOW="
set "ZT_THEME=light"
goto RUN

:RUN
taskkill /F /IM zanting-miao.exe >nul 2>&1
echo.
if defined ZT_SHOW (
    echo   打开子窗口：%ZT_SHOW%
) else (
    echo   打开主界面
)
if defined ZT_THEME echo   主题：浅色
start "" "%EXE%"
echo.
echo   （这个窗口留着，可以接着选；按 0 退出）
timeout /t 2 >nul
goto MENU

:D_LOG
if not exist "%DEP%\日志" (
    echo   还没生成过日志
    pause
    goto MENU
)
start "" "%DEP%\日志"
goto MENU

:D_DEP
if not exist "%DEP%" (
    echo   还没生成过收纳目录
    pause
    goto MENU
)
start "" "%DEP%"
goto MENU

:CLEAN_INI
if exist "%DEP%\信息采集.ini" (
    del /q "%DEP%\信息采集.ini"
    echo   已删掉「信息采集.ini」，下次启动会重新问
) else (
    echo   本来就没有「信息采集.ini」
)
pause
goto MENU

:END
