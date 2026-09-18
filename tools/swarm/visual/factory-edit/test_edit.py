"""Frame-accurate editorial contracts; no Resolve instance or footage required."""

import unittest
import xml.etree.ElementTree as ET
import ctypes
from pathlib import Path

from edit import make_plan, make_fcpxml, replace_range, map_cues
from prepare import lua_literal


class EditorialTest(unittest.TestCase):
    def test_ready_flags_serialize_as_lua_booleans(self):
        self.assertEqual(lua_literal({"ready": True}), '{["ready"]=true}')
        self.assertEqual(lua_literal({"ready": False}), '{["ready"]=false}')

    @unittest.skipUnless(
        Path(
            "/Applications/DaVinci Resolve/DaVinci Resolve.app/Contents/Libraries/Fusion/libluajit-5.1.2.dylib"
        ).exists(),
        "Installed Resolve LuaJIT not available for isolated language-runtime test",
    )
    def test_native_import_handles_missing_io_without_touching_resolve(self):
        # Execute only a stubbed API in an isolated language VM. This does not
        # connect to Resolve or establish native import/render acceptance.
        library = ctypes.CDLL(
            "/Applications/DaVinci Resolve/DaVinci Resolve.app/Contents/Libraries/Fusion/libluajit-5.1.2.dylib"
        )
        library.luaL_newstate.restype = ctypes.c_void_p
        library.luaL_openlibs.argtypes = [ctypes.c_void_p]
        library.luaL_loadstring.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
        library.lua_pcall.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int]
        library.lua_tolstring.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p]
        library.lua_tolstring.restype = ctypes.c_char_p
        library.lua_close.argtypes = [ctypes.c_void_p]
        state = library.luaL_newstate()
        library.luaL_openlibs(state)
        fixture = """
io=nil; os=nil
local imported=0; local exportCount=0; local queued=0; local started=0
local timeline={GetName=function() return "study" end,
 GetStartFrame=function() return 0 end,GetEndFrame=function() return 360 end}
local project={
 GetName=function() return "test" end,
 SetSettings=function() return true end,
 GetTimelineCount=function() return imported end,
 GetTimelineByIndex=function() return timeline end,
 SetCurrentRenderFormatAndCodec=function(_,format,codec)
  return format=="mov" and codec=="verified-codec"
 end,
 SetCurrentRenderMode=function(_,mode) return mode==1 end,
 SetCurrentTimeline=function(_,value) return value==timeline end,
 SetRenderSettings=function(_,settings)
  -- Reproduce unsupported keys observed in the installed native build.
  if settings.ReplaceExistingFilesInPlace~=nil or settings.UniqueFilenameStyle~=nil then return false end
  return settings.UseUniqueFilenames==true and settings.ExportAudio==true
   and settings.AudioBitDepth==24
   and settings.AudioCodec=="lpcm" and settings.TargetDir=="unique-render-dir"
 end,
 AddRenderJob=function() queued=queued+1; return "owned-job-"..queued end,
 StartRendering=function(_,ids) assert(#ids==1 and ids[1]=="owned-job-1"); started=started+1; return true end,
 GetMediaPool=function() return {ImportTimelineFromFile=function(_,path)
  assert(path=="ready.fcpxml"); imported=imported+1
  return timeline
 end} end
}
local manager={GetCurrentProject=function() return project end,SaveProject=function() return true end,
 ExportProject=function() exportCount=exportCount+1; return true end}
resolve={GetProjectManager=function() return manager end}
local config={name="test",drp="unique-output.drp",export_dir="unique-render-dir",timelines={
 {name="study",ready=true,xml="ready.fcpxml",frames=360},
 {name="missing",ready=false,xml="missing.fcpxml",frames=2700}
}}
"""
        assertions = """
engramEdit.import()
assert(imported==1,"Only ready media may be imported")
local jobs=engramEdit.queue("mov","verified-codec","lpcm")
assert(#jobs==1 and queued==1,"Only the imported timeline may be queued")
engramEdit.start()
assert(started==1,"Only this script's owned job may be started")
engramEdit.export()
assert(exportCount==1)
assert(not pcall(engramEdit.export),"Repeated export must be refused")
"""
        try:
            source = fixture + Path(__file__).with_name("resolve.lua").read_text() + assertions
            code = library.luaL_loadstring(state, source.encode())
            if code == 0:
                code = library.lua_pcall(state, 0, 0, 0)
            self.assertEqual(code, 0, library.lua_tolstring(state, -1, None))
        finally:
            library.lua_close(state)

    def test_cut_preserves_discovery_to_changed_construction_at_real_speed(self):
        plan = make_plan("cut30")
        self.assertEqual(sum(c["duration"] for c in plan), 900)
        chain = [c for c in plan if c["label"] == "discovery_to_revised_construction"]
        self.assertEqual(len(chain), 1)
        self.assertEqual(chain[0]["start"], 1200)
        self.assertEqual(chain[0]["duration"], 630)
        self.assertEqual(chain[0]["offset"], 210)
        document = ET.fromstring(make_fcpxml("cut30", plan, {"world": Path("/tmp/world.mov")}, {}))
        clips = document.findall(".//spine/asset-clip")
        self.assertEqual(len(clips), 5)
        self.assertEqual(document.find(".//sequence").get("duration"), "900/30s")
        self.assertFalse(document.findall(".//timeMap"))
        self.assertFalse(document.findall(".//title"))

    def test_native_cad_insert_replaces_only_requested_frames(self):
        clips = replace_range(make_plan("master90"), 1470, 120, "cad")
        self.assertEqual(sum(c["duration"] for c in clips), 2700)
        insert = next(c for c in clips if c["asset"] == "cad")
        self.assertEqual((insert["offset"], insert["start"], insert["duration"]), (1470, 0, 120))
        for left, right in zip(clips, clips[1:]):
            self.assertEqual(left["offset"] + left["duration"], right["offset"])
        with self.assertRaises(ValueError):
            replace_range(make_plan("cut30"), 890, 20, "cad")

    def test_sound_cues_follow_source_cuts_and_study_compression(self):
        cues = [
            dict(start=1080, duration=30, asset="latch"),
            dict(start=1500, duration=30, asset="revision"),
            dict(start=2070, duration=30, asset="battery"),
        ]
        cut = map_cues("cut30", cues)
        self.assertEqual([(c["start"], c["duration"]) for c in cut], [(150, 30), (510, 30)])
        study = map_cues("study12", cues)
        self.assertEqual([(c["start"], c["duration"]) for c in study], [(195, 15)])

    def test_full_master_has_no_source_gaps_and_audio_is_not_repeated_per_shot(self):
        plan = make_plan("master90")
        self.assertEqual(sum(c["duration"] for c in plan), 2700)
        for c in plan:
            self.assertEqual(c["start"], c["offset"])
        document = ET.fromstring(
            make_fcpxml(
                "master90",
                plan,
                {"world": Path("/tmp/full.mov")},
                {"music": Path("/tmp/music.wav"), "effects": Path("/tmp/fx.wav")},
            )
        )
        audio = document.findall('.//asset-clip[@srcEnable="audio"]')
        self.assertEqual(len(audio), 2)
        self.assertEqual({a.get("lane") for a in audio}, {"-1", "-2"})
        self.assertTrue(all(a.get("duration") == "2700/30s" for a in audio))


if __name__ == "__main__":
    unittest.main()
