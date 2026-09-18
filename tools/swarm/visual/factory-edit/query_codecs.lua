-- Read-only native Workspace > Scripts probe. No io, os, external API or settings.
assert(resolve, "Run inside Resolve")
local project = assert(resolve:GetProjectManager():GetCurrentProject(), "No current project")
local function printMap(label, values)
  print("ENGRAM_CODECS_BEGIN " .. label)
  for name, identifier in pairs(values or {}) do
    print(tostring(name) .. " = " .. tostring(identifier))
  end
  print("ENGRAM_CODECS_END " .. label)
end
print("ENGRAM_CODECS_PROJECT " .. project:GetName())
printMap("formats",project:GetRenderFormats())
printMap("mov_video",project:GetRenderCodecs("mov"))
printMap("mov_audio",project:GetAudioRenderCodecs("mov"))
printMap("mp4_video",project:GetRenderCodecs("mp4"))
printMap("mp4_audio",project:GetAudioRenderCodecs("mp4"))
