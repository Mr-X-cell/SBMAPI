# SBMAPI
The Slayblade Modding API is tool to hook into and mod the functions of the game Slayblade using Lua and JSON.

# Installation
To install the mod loader download the .zip file in the releases section and extract the contents within your Slayblade directory (Where Slayblade.exe is located.)
Double click the `SBMAPI-installer.exe` and wait for the installation process to finish.
Once installed click the `SBMAPI.exe` file to launch the game.
If installed correctly a console window should appear and the core mods will begin initializing.
The game will then start.

# Core mods
Within the zip file are 4 core mods 
- Bladelib
- Nodelib
- Stadiumlib
- Physicslib
## Bladelib
Bladelib is a mod that allows for the addition of new parts to the game by using eeither the `addpart()` function or by using a `content.json` file.
## Nodelib
This library mod adds "campaigns" to the game by allowing a modder to add sequential named battles with custom opponents with custom parts. The library's name comes from the `spawnode()` function. 
## Stadiumlib
Stadiumlib is a WIP library mod that uses drawing and physics tools to add stadium hazards to Slayblade arenas.
## Physicslib
Physics lib is a mod that overhauls the Slayblade physics and drawing engine to allow for custom part heights, center of mass calculations, and point of inertia stats. 