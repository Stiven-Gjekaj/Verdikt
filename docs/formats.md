# Supported formats

Verdikt finds the format of a file from its first bytes, not from its
extension. A `.pak` file that is a zip archive works.

| Format | Games | Notes |
|---|---|---|
| zip | Any | Deflate, Deflate64, BZip2, and LZMA. Encrypted entries are not supported. |
| 7z | Any | LZMA, LZMA2, BZip2, Deflate, and PPMd. Encrypted archives are not supported. |
| BSA 103 | Oblivion | zlib. |
| BSA 104 | Fallout 3, Fallout: New Vegas, Skyrim | zlib. Embedded file names are supported. |
| BSA 105 | Skyrim Special Edition | LZ4. |
| BA2 1, 7, 8 | Fallout 4, Fallout 76 | General files (`GNRL`) and textures (`DX10`). zlib. |
| BA2 2, 3 | Starfield | General files and textures. zlib, or LZ4 in version 3. |
| Folder | Any | Symbolic links are not followed. |

## Archives inside a mod

When a mod holds a BSA or BA2 archive, Verdikt opens it and adds its files
to the mod with the name of the archive. Then it can find a conflict
between a loose file of one mod and an archived file of another mod. The
largest archive that Verdikt opens is 2 GiB.

## Textures in BA2 archives

A BA2 texture archive does not hold the DDS file itself. It holds the pixel
data and a short description of the texture. Verdikt hashes the description
and the pixels. Two BA2 textures with the same pixels agree. A BA2 texture
and a loose DDS file with the same pixels do not agree, because the loose
file has a DDS header.

## How the readers are tested

The tests build small BSA and BA2 archives in memory from the published
format, and then read them. The repository holds no game files.
