"""Synthetic selector fixtures, no desktop package or user data needed."""
from hashlib import sha256
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory
import unittest
import effort

# Independent small, syntax-checkable fragments with mangled names and indices
# deliberately different from the shipping build.
COMPOSER = b'''
function composer(){
 const key="composer.intelligenceDropdown.lockedModel.effortTooltip.v2";
 const {serviceTierDefaults:aa,conversationId:thread,hasThreadResumeFailed:ab}=args;
 let a=0,h=null!=root,z=void 0!==label&&label&&!hidden&&!h,special=flag&&agent?.isAeon!==!0,alt=special||account&&agent?.isAeon!==!0,meta=(0,find.bs)(list,chosen),disabled=auth?.authMethod==="copilot"||models?.find(it=>{let{model:entry}=it;return entry.model===chosen})?.disabledReason!=null,picks=(0,api.uR)(list,chosen);memo[314]!==allowed?run():0;
 let first=0,mode=null!=(0,power.ig)(defaults,chosen,level)?preference??"default":"model",ticks=defaults;
 if(ok)(ticks=filtered.filter(r=>r.model===chosen).map(conv));let fallback=(0,power.Pd)(ticks);
 let y=1,valid=(0,check.eE)(active)&&"persistent"!==active,w=null==thread?1:2;
 const options={onSelectModel:(to,effort)=>{pick(to,effort,to===chosen?void 0:{persistAsDefault:!0})}};
 ((out={values:{supportsPersistent:t.some(isP)}}));let end;
 function isP(item){let{reasoningEffort:l}=item;return"persistent"===l}
}
function popover(){
 const {powerSelections:q,reasoningEffort:current,reasoningEffortDisabled:d,model:x,modelPickerTriggerConfig:trigger,models:items,modelOptions:y}=props;
 let before=0,levels=(0,foo.uR)(items,x),selected=(0,foo.MD)(current,levels);
}
'''
SLIDER = b'''
function draw(){
 const key="composer.modelPicker.lockedModel.ariaLabel";
 function hide(arg){let{reasoningEffort:level}=arg;return"persistent"!==level}
 let a=1,options=values.filter(hide),steps=null==last?options:[...options,last],n=steps.length;
}
'''


def fixture(tag="1", composer=COMPOSER, slider=SLIDER):
    assets = {}
    body = b""
    for k, content in [("before", b"a"), ("composer", composer), ("slider", slider), ("after", b"last")]:
        digest = sha256(content).hexdigest()
        assets[f"{k}.{tag}.js"] = dict(offset=str(len(body)), size=len(content),
                                      integrity=dict(algorithm="SHA256", hash=digest,
                                                     blocks=[digest], blockSize=4194304))
        body += content
    return effort.encode({"files":{"webview":{"files":{"assets":{"files":assets}}}}}) + body


class TestAdaptation(unittest.TestCase):
    def test_renamed_identifiers(self):
        for version in ("one", "two"):
            source = COMPOSER.replace(b"chosen", b"$x").replace(b"314", b"7")
            plan = effort.locate(fixture(version, source))
            self.assertEqual([len(x) for x in plan.values()], [5, 1])
            self.assertIn("x_.model===x", str(plan))
            self.assertIn("!agent?.isAeon&&!disabled", str(plan))
            self.assertIn('allowed.has("persistent")', str(plan))
            self.assertIn("persistAsDefault:!1", str(plan))

    def test_no_partial_or_ambiguous_adaptation(self):
        for raw in (fixture(slider=b"missing"),
                    fixture(composer=COMPOSER+COMPOSER),
                    fixture(composer=COMPOSER.replace(b"pick(to,effort",b"pick(unknown,effort")),
                    fixture(slider=SLIDER.replace(b"persistent",b"new_mode"))):
            with self.assertRaises(effort.Unsupported):
                effort.locate(raw)

    def test_corrupt_or_foreign_data(self):
        for raw in (b"", b"unexpected header"*6, fixture()[:30]):
            with self.assertRaises((effort.Unsupported, effort.struct.error)):
                effort.locate(raw)

    def test_roundtrip_and_idempotence(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            archive = root/effort.RESOURCE.relative_to("/")
            archive.parent.mkdir(parents=True)
            node = shutil.which("node") or "/usr/lib/chatgpt/resources/node"
            shutil.copyfile(node, archive.with_name("node"))
            archive.with_name("node").chmod(0o755)
            def run(action="sync"):
                return effort.run(root,action)["result"]
            raw = fixture()
            archive.write_bytes(raw)
            archive.chmod(0o644)
            self.assertEqual(run(),"disabled")
            self.assertEqual(run("enable"),"adapted")
            first = archive.stat().st_ino
            self.assertEqual(run(),"adapted")
            self.assertEqual(archive.stat().st_ino,first)
            self.assertEqual(run("disable"),"restored")
            self.assertEqual(archive.read_bytes(),raw)
            self.assertEqual(run("enable"),"adapted")
            unknown = fixture("new",slider=b"unknown")
            archive.write_bytes(unknown)
            self.assertEqual(run(),"skipped")
            self.assertEqual(run("remove"),"unchanged")
            self.assertEqual(archive.read_bytes(),unknown)
            for corrupt in (raw.replace(b"function draw()",b"function drAw()"),
                            fixture(slider=SLIDER+b" invalid syntax }")):
                archive.write_bytes(corrupt)
                self.assertEqual(run(),"skipped")
                self.assertEqual(archive.read_bytes(),corrupt)


if __name__ == "__main__":
    if len(sys.argv)>1 and sys.argv[1]=="fixture":
        Path(sys.argv[2]).write_bytes(fixture(sys.argv[3]))
    else:
        unittest.main()
