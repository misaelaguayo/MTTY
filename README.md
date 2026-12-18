# MTTY

Simple terminal written in rust

![Image 1](https://github.com/user-attachments/assets/dc1edc01-d569-4b1b-b56e-889eea88f54c)
 

![Image 2](https://github.com/user-attachments/assets/f16bba0f-9a37-45f4-be57-8684d4b201fe)
 
Uses [pseudoterminal](https://en.wikipedia.org/wiki/Pseudoterminal) implementation by using rust to call c syscalls safely for calls necessary to create a terminal parent/child communication. 

The program takes the child end and writes user input into it. Which then gets forwarded to parent side to the underlying shell which could be nushell or zsh or any other.
The application is gpu accelerated and escape codes are handled by alacritty ansi parser. Not all codes are implemented
