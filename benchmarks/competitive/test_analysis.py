import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
import json
from collections import Counter
import statistics as st
from analysis import admitted, audit, draws, operations, paired, quantile, table, timings
from run import plan, resume, SEED

class Tests(unittest.TestCase):
    def test_paired_not_ratio_of_medians(self):
        a={2:50,1:110,3:410}
        b={3:100,1:1,2:10}
        result=paired(a,b,1)
        self.assertEqual(result["median"],5)
        self.assertNotEqual(result["median"],st.median(a.values())/st.median(b.values()))
        self.assertEqual((result["lo"],result["hi"]),(4.1,110))
        self.assertEqual(sum(draws(1,3).values()),10000)
        self.assertEqual(sum(draws(2,21).values()),10000)
        self.assertNotEqual(draws(1,21),draws(2,21))

    def test_missing_and_clock(self):
        self.assertIsNone(paired({1:12},{2:8},1))
        self.assertIsNone(paired({1:12},{1:0},1))
        p=paired({1:0,2:0,3:40,4:90},{1:8,2:0,3:10,4:10,5:4},1)
        self.assertEqual((p["n"],p["median"]),(2,6.5))
        self.assertAlmostEqual(quantile([1,2,4,8],.75),5.0)

    def test_units_and_rates(self):
        r=dict(n=1,cycles=5,ns=12800,horizon=0,engine="native",first=9,direct=15)
        self.assertEqual(operations("batch_fp",r),(1280,"calcul"))
        self.assertEqual(timings("native","batch_fp",r)["hot"],10)
        self.assertEqual(operations("path",dict(r,n=1590)),(5,"parcours"))
        self.assertEqual(operations("hvac",dict(r,n=1584)),(7920,"tick"))
        self.assertEqual(timings("native","decisions",dict(r,horizon=10)),{"usage":15})
        self.assertNotIn("prep",timings("mimas","pass",dict(r,prep=5)))
        blocks=[dict(campaign=1,block=1,horizon=0,case="batch_fp",rows=[r])]
        self.assertEqual(table(blocks)[1,"batch_fp",0,"hot","native"]["rate"],100_000_000)
        with self.assertRaises(ValueError): table(blocks+blocks)

    def test_bad_output_excluded(self):
        record={"status":"ok","n":1,"prefixes":{"1":[42,0,0,0]},"cycle":[42,0,0,0]}
        refs={"pass":{"vm":record}}
        good=dict(engine="vm",n=1,cycles=2,ns=94,horizon=0,a=42,b=0,c=0,first_calls=0,x=84,y=0,z=0,calls=0)
        self.assertTrue(admitted(refs,"pass",good))
        wrong=[dict(good,x=85),dict(good,calls=1),dict(good,a=41),dict(good,engine="absent")]
        self.assertFalse(any(admitted(refs,"pass",r) for r in wrong))
        record["status"]="invalid"
        self.assertFalse(admitted(refs,"pass",good))

    def test_resume_rejects_stale_code_and_incomplete_block(self):
        with TemporaryDirectory() as folder:
            path=Path(folder)/"blocks.jsonl"
            schedule=list(plan(SEED,True))
            block=dict(schedule[0],harness="a",rows=[dict(engine=e) for e in schedule[0]["order"]])
            line=json.dumps(block)+"\n"
            path.write_text(line+"{")
            self.assertEqual(resume(path,schedule,"a"),1)
            self.assertEqual(path.read_text(),line)
            self.assertTrue((path.parent/"invalid.jsonl").exists())
            with self.assertRaises(ValueError): resume(path,schedule,"b")
            with self.assertRaises(ValueError): resume(path,list(plan(SEED+1,True)),"a")

    def test_balanced_and_seeded(self):
        full=list(plan(SEED,False))
        self.assertEqual(full,list(plan(SEED,False)))
        self.assertNotEqual(full,list(plan(SEED+1,False)))
        self.assertEqual(len(full),1680)
        self.assertEqual(len(list(plan(SEED,True))),40)
        positions=audit(full)
        self.assertEqual(positions[1,"integer",0,"native"],Counter({j:3 for j in range(7)}))
        self.assertEqual(set(b["order"].index("grain") for b in full if "grain" in b["order"]),set(range(8)))

if __name__=="__main__": unittest.main()
