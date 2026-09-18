-- Loaded by dofile() INSIDE Resolve's Lua Console. No external API settings.
-- prepare.py prepends config. Loading defines functions; it changes no project.
assert(resolve, "Run in Resolve Workspace > Console, Lua mode")
local pm = assert(resolve:GetProjectManager())
local jobs = {}
local exported = false
local function current()
  local project = assert(pm:GetCurrentProject(), "No current project")
  assert(project:GetName() == config.name, "Select the intended Engram project first")
  return project
end
local function timelines(project)
  local result = {}
  for i = 1, project:GetTimelineCount() do
    local timeline = project:GetTimelineByIndex(i)
    result[timeline:GetName()] = timeline
  end
  return result
end
engramEdit = {}
function engramEdit.import(onlyName)
  local project = pm:GetCurrentProject()
  if not project or project:GetName() ~= config.name then
    project = assert(pm:CreateProject(config.name), "Project name exists; load it explicitly or generate a new name")
  end
  assert(project:SetSettings({timelineResolutionWidth="1920", timelineResolutionHeight="1080", timelineFrameRate="30"}))
  local known = timelines(project)
  for _, entry in ipairs(config.timelines) do
    if not onlyName or entry.name == onlyName then
    if entry.ready and not known[entry.name] then
      local timeline = assert(project:GetMediaPool():ImportTimelineFromFile(entry.xml, {timelineName=entry.name,importSourceClips=true}), "Import failed: " .. entry.xml)
      assert(timeline:GetEndFrame()-timeline:GetStartFrame() == entry.frames, "Imported timeline duration mismatch")
      print("Imported " .. entry.name .. " (" .. entry.frames .. " frames)")
    elseif known[entry.name] then
      print("Preserved existing timeline " .. entry.name .. "; use a new project for revised interchange")
    else
      print("Pending media at generation time: " .. entry.name .. "; regenerate after source capture")
    end
    end
  end
  assert(pm:SaveProject())
  print("Import complete. Inspect picture, grade and listen before queuing renders.")
end
function engramEdit.export()
  current()
  assert(not exported, "This loaded script already exported its unique DRP; regenerate for another export")
  assert(pm:SaveProject())
  assert(pm:ExportProject(config.name,config.drp,true), "DRP export failed")
  exported = true
  print(config.drp)
end
function engramEdit.formats(extension)
  local project = current()
  return extension and project:GetRenderCodecs(extension) or project:GetRenderFormats()
end
function engramEdit.queue(format,codec,audioCodec)
  local project = current()
  assert(format and codec and audioCodec, "Supply actual codec IDs from installed Resolve; no guessed codec fallback")
  assert(project:SetCurrentRenderFormatAndCodec(format,codec))
  assert(project:SetCurrentRenderMode(1))
  local known = timelines(project)
  jobs = {}
  for _, entry in ipairs(config.timelines) do
    local timeline = known[entry.name]
    if timeline then
      assert(project:SetCurrentTimeline(timeline))
      assert(timeline:GetEndFrame()-timeline:GetStartFrame() == entry.frames)
      assert(project:SetRenderSettings({SelectAllFrames=true,TargetDir=config.export_dir,CustomName=entry.name,
        FormatWidth=1920,FormatHeight=1080,FrameRate=30,ExportVideo=true,ExportAudio=true,
        AudioCodec=audioCodec,AudioBitDepth=24,AudioSampleRate=48000,DataBurnIn="None",
        UseUniqueFilenames=true,UniqueFilenameStyle=1}))
      local id = assert(project:AddRenderJob())
      table.insert(jobs,id)
      print(entry.name .. " render job: " .. id)
    end
  end
  assert(#jobs > 0, "No imported timelines")
  return jobs
end
function engramEdit.start()
  assert(#jobs > 0, "Queue this script's jobs first")
  assert(current():StartRendering(jobs,false))
end
function engramEdit.status()
  local project = current()
  local result = {}
  for _, id in ipairs(jobs) do result[id] = project:GetRenderJobStatus(id) end
  return result
end
print("Engram editorial functions ready: import, export, formats, queue, start, status")
