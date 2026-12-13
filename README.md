# Codex Lab 0.1.0-rc1

Фоновые команды, анализ логов и проверка файлов модов на Windows. Локальный режим работает без Hyper-V, SSH и второго монитора.

## Быстрый старт
Распакуй папку Codex-Lab в домашнюю папку Windows. Нужен PowerShell 7.4+ (pwsh), для модов и самопроверки также Python 3.11+ в PATH. В PowerShell выполни

~~~powershell
Set-Location "$HOME/Codex-Lab/outputs"
./Test-Local.ps1
./Watch-Lab.ps1 -Local -Path . -Task Demo -Run { 'Готово' } -Full
~~~

Если Python установлен отдельно, укажи -Python с полным путём к python.exe для Test-Local или Check-Lab. Для подключения к Codex скопируй папку outputs/lab в ~/.codex/skills/ без замены существующего навыка. При другой установке поправь переменную $L в SKILL.md. Для запуска укажи /lab и задачу.

## Работа

~~~powershell
./Log-Lab.ps1 -Path ./build.log
./Check-Lab.ps1 -Path ./MyMod -Profile Skyrim
./Check-Lab.ps1 -Path ./AnotherMod -Profile RimWorld -Full
~~~

Подставь свои пути. Выбирай отдельную папку мода. Проверяются XML и JSON, заголовки плагинов, имена скриптов и некоторые форматы Skyrim. Подробности в lab/mods.md. Для RimWorld проверяется синтаксис XML, совместимость модов с игрой не проверяется. Ошибки, пропуски и пустая выборка прерывают команду. Отчёт current.json и кэш остаются в %LOCALAPPDATA%/Codex-Lab/checks по идентификатору проекта. Они могут содержать имена файлов и сообщения об ошибках. Не публикуй их. Watch-Lab выполняет доверенные команды с правами текущего пользователя. Отдельный рабочий стол Windows не изолирует файлы и сеть. Инструкции по окнам в lab/windows.md.

## Дополнительный режим Hyper-V

Это исходники интеграции для подготовленного стенда. Установщика гостя и образа в архиве нет. Нужны второй монитор, Hyper-V, OpenSSH, ThreadJob, Debian с X11, пользователем lab и настроенными скриптами desktop в ~/.local/lab. Для запуска используется VM Codex-Lab. В соседней с outputs папке work должны быть личный SSH-ключ labkey, файл known_hosts lab_host с проверенным ключом для псевдонима codex-lab, vm.id с GUID машины и vm.mac с MAC виртуального адаптера через дефисы. Не выкладывай work. Запуск может запросить UAC. Через пять минут простоя стенд сохраняет состояние VM.

Только для подготовленного стенда используй Start-Lab, Invoke-Lab, Panel-Lab, Watch-Lab без -Local и Check-Lab с -Guest. Гостевая проверка передаёт выбранные файлы или заголовки в VM. Не передавай секреты. Test-Checks требует VM. Test-Local обходится без неё.
