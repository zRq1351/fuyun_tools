@echo off
REM ============================================================
REM  快速本地打包：只出 exe，不做 NSIS 安装包
REM  用途：日常迭代验证（比完整 tauri build 少 1~2 分钟打包+安装）
REM  发布请仍用 tauri-build.bat
REM ============================================================
setlocal
call env.bat x64-windows-static-md 0 dynamic || exit /b 1

echo [1/2] 构建前端...
pushd src
call npm run build || (popd & exit /b 1)
popd

echo [2/2] 编译 release exe（lld 链接 + thin LTO）...
pushd src-tauri
cargo build --release --features longshot-opencv || (popd & exit /b 1)
popd

echo.
echo 产物: src-tauri\target\release\fuyun_tools.exe
echo 覆盖安装目录请先退出应用，再执行：
echo   copy /Y src-tauri\target\release\fuyun_tools.exe "D:/tools/fuyun_tools/fuyun_tools.exe"
endlocal
