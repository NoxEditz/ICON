@echo off
cd /d "%~dp0"
"%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /out:ICON.exe /r:System.Web.Extensions.dll Icon.cs
if errorlevel 1 (pause) else (start "" ICON.exe)
