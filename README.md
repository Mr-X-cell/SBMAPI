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

# Example mods
Included in the zip are 3 example mods:

The *Slaypizza* mod is a mod where you battle your way through 3 of the employees of a Slayblading pizzeria. Once defeated they will drop pizza themed parts. It shows you how to develop campaigns and create unlockable parts.

The *Xrails* mod add tracks to arenas that let you accelerate around the arena to deal more damage to opponents.

The *Spartan Aphrodite* mod adds some new parts using a content .json file as well as adds a part with custom special move through the use of Lua scripting.