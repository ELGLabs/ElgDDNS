@echo off
setlocal
rem Run with Task Scheduler under the account that created the DPAPI vault.
set "ELGDDNS_SERVICE=1"
set "ELGDDNS_INTERVAL_MINUTES=1"
"%~dp0elglabs.exe" < NUL
exit /b %ERRORLEVEL%
