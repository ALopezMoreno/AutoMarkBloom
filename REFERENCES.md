# References

Everything AutoMarkBloom cites, measures or builds on. The BibTeX for each
entry is in [`references.bib`](references.bib), under the key shown in brackets.

**Keeping it current.** Whenever a new paper, dataset, scan, video or photo set
is used (in code, docs, a tuning run or a figure), add it here and to
`references.bib` in the same change. Check every field against the publisher,
Crossref, PubMed/PMC or the dataset's own page, never from memory, and leave out
any field you could not check. For data, record the licence, and keep anything
without an open licence out of the repository (raw downloads live in the
project's shared files under `automark-bloom/references/`).

Last checked: 2 December 2026.

## Rose petal image datasets

| Source | Licence | Notes |
|---|---|---|
| Sabale, A., Kapse, D., Mehta, M., Kadam, R., Chavhan, P. G., Rathod, P. & Kaur, G. (2025). *RosePixels: The Dutch Rose Petals Classification Dataset*, v3. Mendeley Data. [doi:10.17632/y53kbt9jss.3](https://doi.org/10.17632/y53kbt9jss.3) `[Sabale2025RosePixels]` | CC BY 4.0 | 1,906 petal photos, 8 colour and 3 health classes. No linked paper found. |
| Sabale, A. et al. (2026). *RoseVisuals: Multi-class Dutch Rose Petal Dataset From Controlled Environment*, v5. Mendeley Data. [doi:10.17632/f44jwtbfjg.5](https://doi.org/10.17632/f44jwtbfjg.5) `[Sabale2026RoseVisualsData]` | CC BY 4.0 | 1,995 petal photos under controlled lighting. |
| Sabale, A., Kapse, D., Mehta, M., Patil, R. R., Kaur, G., Tejani, G. G., Mhetre, H. V., Yenkikar, A., Patil, A. V. & Veerendra, A. S. (2026). RoseVisuals: A multi-class Dutch rose petal images dataset for automated health and pigmentation classification via deep learning. *Scientific Data* 13, 1209. [doi:10.1038/s41597-026-07630-4](https://doi.org/10.1038/s41597-026-07630-4) `[Sabale2026RoseVisuals]` | CC BY 4.0 | The paper describing RoseVisuals. Its Data Records section cites v4 and its Data availability section v5; we use v5. |

## Reference flowers: scans, footage, photos

| Source | Licence | Used as |
|---|---|---|
| Ijiri, T., Yoshizawa, S., Yokota, H. & Igarashi, T. (2014). Flower modeling via X-ray computed tomography. *ACM Transactions on Graphics* 33(4) (SIGGRAPH 2014). [doi:10.1145/2601097.2601124](https://doi.org/10.1145/2601097.2601124) `[Ijiri2014FlowerCT]` | paper | Must be cited whenever the CT rose is used. |
| RIKEN [Flower CT Volume Library](https://www2.riken.jp/brict/Ijiri/flowerctlib/index.html), rose 20131201_mRay_Rosa `[RIKENFlowerCTRosa]` | Academic use with citation of Ijiri et al. 2014; no open licence | CT rose: per-petal opening angles, real petal outlines (`tools/blade/real_outlines.py`). Kept out of the repo. |
| Zuzka Slaninková, [Time lapse of Peony flower blooming](https://commons.wikimedia.org/wiki/File:Time_lapse_of_Peony_flower_blooming.webm), Wikimedia Commons `[SlaninkovaPeonyCommons]` | CC BY 3.0 | Opening time-lapse, `commons-peony-blooming` |
| Alex Tr, [Time-lapse of opening red rose isolated on black background](https://commons.wikimedia.org/wiki/File:Time-lapse_of_opening_red_rose_isolated_on_black_background.Blooming_red_roses_flower_buds.webm), Wikimedia Commons `[AlexTrRoseCommons]` | CC BY 3.0 | `commons-red-rose-on-black` |
| SardonicMeow, [Time lapse of a gardenia flower opening](https://commons.wikimedia.org/wiki/File:Time_lapse_of_a_gardenia_flower_opening.webm), Wikimedia Commons `[SardonicMeowGardeniaCommons]` | CC BY 3.0 | `commons-gardenia-opening` |
| Openfootage, [Timelapse peony opening bloom](https://www.openfootage.net/timelapse-peony/) (PAL download) `[OpenfootagePeony]` | CC BY 4.0 (PAL/NTSC downloads only; HD is royalty-free, not CC) | `openfootage-peony-pal` |
| Leaves and Spines, two peony time-lapses on YouTube, supplied by Andres: `andres-peony-a` (top view) is 'Sarah Bernhardt' and `andres-peony-b` (side view) is likely 'Jules Elie' `[LeavesAndSpinesPeonies]` | Not stated: measurement only, never redistributed | `andres-peony-a`, `andres-peony-b`. Video URLs still to be added. |
| iNaturalist contributors, garden rose (5,478) and garden peony (about 1,144) observation photos, via the iNaturalist API `[iNaturalistGardenRoses]` | CC0 or CC BY only (roses: 3,825 CC BY, 1,653 CC0) | Shape and colour references. Per-photo credits in each folder's `CREDITS.csv`; credit CC BY photos individually wherever one is shown. |

**Still to add when used:**

- **GBIF**: nothing has been downloaded through GBIF yet (the photos above came straight from iNaturalist). If a GBIF download is used, cite its download DOI.

## Sketchfab scans

26 rose and peony models (21 roses, 5 peonies), downloaded 2 December 2026 as glTF into `automark-bloom/references/raw/sketchfab/` in project files, with `CREDITS.csv`. Licences are as Sketchfab lists them. Credit each model by title, author and link wherever it is shown or measured.

| Model | Author (Sketchfab user) | Licence | Key |
|---|---|---|---|
| [Baby Sun Rose Plant - #AgisoftNatureChallenge](https://sketchfab.com/3d-models/03a8c2795af344c4aa37b2ef9e268468) | DuckbillStudio | CC Attribution | `SketchfabRose03a8c279` |
| [Pink rose](https://sketchfab.com/3d-models/3a56a21aae594934aae7f9daa1bfd5b4) | edemaistre | CC Attribution | `SketchfabRose3a56a21a` |
| [Dried Roses Bouquet - Floral Scan](https://sketchfab.com/3d-models/402db57f1c3b46f8946376f8e402db4a) | David.Antalek | CC Attribution | `SketchfabRose402db57f` |
| [Rose Branch](https://sketchfab.com/3d-models/42b44a59993847d58ae0cf5ef8cef4b7) | thesidekick | CC Attribution | `SketchfabRose42b44a59` |
| [Rose Scan](https://sketchfab.com/3d-models/48bc8f9448184489807301064d5dd538) | 0BNDT | CC Attribution | `SketchfabRose48bc8f94` |
| [Pink Rose](https://sketchfab.com/3d-models/60514b3b9bf244dea1ea8f3c8f6c6124) | mtaesiri | CC Attribution | `SketchfabRose60514b3b` |
| [rose flower](https://sketchfab.com/3d-models/65df7c2d34ca47d4ae0c0e2b91850ee7) | scanimat | CC Attribution | `SketchfabRose65df7c2d` |
| [Red rose](https://sketchfab.com/3d-models/74520e87c3ed46898668c83356dd9cfa) | thesidekick | CC Attribution | `SketchfabRose74520e87` |
| [Sharme Rose in 2022 Spring (シャルム）](https://sketchfab.com/3d-models/7ca6e40fb7b1413dada653114b80e418) | Akiko_NAKAMUR | CC Attribution | `SketchfabRose7ca6e40f` |
| [Dried Yellow Rose](https://sketchfab.com/3d-models/829c589920cd4991bd563f383956ec4a) | 3rik | CC Attribution | `SketchfabRose829c5899` |
| [Elina Rose 2022 Spring](https://sketchfab.com/3d-models/a4b9350d30e746f89888b293f3313ab0) | Akiko_NAKAMUR | CC Attribution | `SketchfabRosea4b9350d` |
| [Rose scan](https://sketchfab.com/3d-models/ac1065a7331a4532b5548dcf70599e57) | marcodesimone888 | CC Attribution | `SketchfabRoseac1065a7` |
| [Rose in a pot](https://sketchfab.com/3d-models/b18150226582443aa0cfeeae531f3503) | thesidekick | CC Attribution | `SketchfabRoseb1815022` |
| [Rose Yokohama（ローズ・ヨコハマ）](https://sketchfab.com/3d-models/b3b0aa33f8484bd3b003c2902399c7ac) | Akiko_NAKAMUR | CC Attribution | `SketchfabRoseb3b0aa33` |
| [Rose](https://sketchfab.com/3d-models/c269c1cbac29486b969f6a926612298e) | scaniverse | CC Attribution | `SketchfabRosec269c1cb` |
| [Distant Drams Rose 2022 Spring](https://sketchfab.com/3d-models/c348ab02dbdf47da965a599adc547d7c) | Akiko_NAKAMUR | CC Attribution | `SketchfabRosec348ab02` |
| [Rose Odeur d'Amour in 2022 Spring (オドゥールダムール）](https://sketchfab.com/3d-models/c3726e993dc74e1e8e704fb6eb066864) | Akiko_NAKAMUR | CC Attribution | `SketchfabRosec3726e99` |
| [Rose scan for Valentine's Day 2023](https://sketchfab.com/3d-models/d61b6e544bca4e8fa4921f4ba80384e4) | Austin.Beaulier | Free Standard (not CC; keep out of the repo) | `SketchfabRosed61b6e54` |
| [Pierre de Ronsard rose (ピエール・ドゥ・ロンサール)](https://sketchfab.com/3d-models/da4cbadd69c544368bb0fe2c128b1685) | Akiko_NAKAMUR | CC Attribution | `SketchfabRoseda4cbadd` |
| [Flower-Rose](https://sketchfab.com/3d-models/e010a0d8949f47d68604cc31749210ee) | dillandylan | CC Attribution | `SketchfabRosee010a0d8` |
| [Preserved Rose with Grass Decoration](https://sketchfab.com/3d-models/f61ea994f0824a64860ed2dcbe445995) | FireSky_X | CC Attribution | `SketchfabRosef61ea994` |
| [Pink Peony](https://sketchfab.com/3d-models/1ce8ca97769a439aa83ee1e13fd75db7) | thesidekick | CC Attribution | `SketchfabPeony1ce8ca97` |
| [Peony Scan](https://sketchfab.com/3d-models/362706d5511c4250bc419c6f5ef4f2ae) | jeanniehuang | CC Attribution | `SketchfabPeony362706d5` |
| [Peony](https://sketchfab.com/3d-models/4a90c5fa3d824d1d87cd63bbae14ca59) | terrielsimmons | CC Attribution | `SketchfabPeony4a90c5fa` |
| [Peony Scan](https://sketchfab.com/3d-models/7141040d03dd47be862414f1e4e23709) | jeanniehuang | CC Attribution | `SketchfabPeony7141040d` |
| [Peony point cloud](https://sketchfab.com/3d-models/abb162b6d1df49ec9cfa85ad4ca775e6) | terrielsimmons | CC Attribution | `SketchfabPeonyabb162b6` |

## Shape description and morphometrics

- Kuhl, F. P. & Giardina, C. R. (1982). Elliptic Fourier features of a closed contour. *Computer Graphics and Image Processing* 18(3), 236–258. [doi:10.1016/0146-664X(82)90034-X](https://doi.org/10.1016/0146-664X(82)90034-X) `[Kuhl1982EFD]`. Used by `core/src/efd.rs` and the blade study.
- Bonhomme, V., Picq, S., Gaucherel, C. & Claude, J. (2014). Momocs: outline analysis using R. *Journal of Statistical Software* 56(13), 1–24. [doi:10.18637/jss.v056.i13](https://doi.org/10.18637/jss.v056.i13) `[Bonhomme2014Momocs]`
- Iwata, H. & Ukai, Y. (2002). SHAPE: a computer program package for quantitative evaluation of biological shapes based on elliptic Fourier descriptors. *Journal of Heredity* 93(5), 384–385. [doi:10.1093/jhered/93.5.384](https://doi.org/10.1093/jhered/93.5.384) `[Iwata2002SHAPE]`
- Yoshioka, Y., Iwata, H., Ohsawa, R. & Ninomiya, S. (2005). Quantitative evaluation of the petal shape variation in *Primula sieboldii* caused by breeding process in the last 300 years. *Heredity* 94(6), 657–663. [doi:10.1038/sj.hdy.6800678](https://doi.org/10.1038/sj.hdy.6800678) `[Yoshioka2005Primula]`. Petal outlines measured with SHAPE.
- Chitwood, D. H. & Otoni, W. C. (2017). Morphometric analysis of *Passiflora* leaves: the relationship between landmarks of the vasculature and elliptical Fourier descriptors of the blade. *GigaScience* 6(1), 1–13. [doi:10.1093/gigascience/giw008](https://doi.org/10.1093/gigascience/giw008) `[Chitwood2017Passiflora]`
- Chitwood, D. H. et al. (2016). Climate and developmental plasticity: interannual variability in grapevine leaf morphology. *Plant Physiology* 170(3), 1480–1491. [doi:10.1104/pp.15.01825](https://doi.org/10.1104/pp.15.01825) `[Chitwood2016Grapevine]`
- Li, M., An, H., Angelovici, R., … Chitwood, D. H. (2018). Topological data analysis as a morphometric method: using persistent homology to demarcate a leaf morphospace. *Frontiers in Plant Science* 9, 553. [doi:10.3389/fpls.2018.00553](https://doi.org/10.3389/fpls.2018.00553) `[Li2018PersistentHomology]`
- Gielis, J. (2003). A generic geometric transformation that unifies a wide range of natural and abstract shapes. *American Journal of Botany* 90(3), 333–338. [doi:10.3732/ajb.90.3.333](https://doi.org/10.3732/ajb.90.3.333) `[Gielis2003Superformula]`

Chitwood's published shape work found so far is on leaves; no Chitwood paper on petals turned up, so add one only if a specific paper is named.

## Petal growth and flower opening

- Green, A. A., Kennaway, J. R., Hanna, A. I., Bangham, J. A. & Coen, E. (2010). Genetic control of organ shape and tissue polarity. *PLoS Biology* 8(11), e1000537. [doi:10.1371/journal.pbio.1000537](https://doi.org/10.1371/journal.pbio.1000537) `[Green2010OrganShape]`. Coen lab growth model of the snapdragon petal.
- Cui, M.-L., Copsey, L., Green, A. A., Bangham, J. A. & Coen, E. Quantitative control of organ shape by combinatorial gene activity. *PLoS Biology*. [doi:10.1371/journal.pbio.1000538](https://doi.org/10.1371/journal.pbio.1000538) `[Cui2010OrganShape]`. Companion paper (year and volume not yet checked).
- Liang, H. & Mahadevan, L. (2011). Growth, geometry, and mechanics of a blooming lily. *PNAS* 108(14), 5516–5521. [doi:10.1073/pnas.1007808108](https://doi.org/10.1073/pnas.1007808108) `[Liang2011Lily]`
- Zhang, Y., Cohen, O. Y., Moshe, M. & Sharon, E. (2025). Geometrically frustrated rose petals. *Science*. [doi:10.1126/science.adt0672](https://doi.org/10.1126/science.adt0672) `[Zhang2025RosePetals]`
- Ma, N. et al. (2008). Rh-PIP2;1, a rose aquaporin gene, is involved in ethylene-regulated petal expansion. *Plant Physiology* 148(2), 894–907. [doi:10.1104/pp.108.120154](https://doi.org/10.1104/pp.108.120154) `[Ma2008RosePetal]`
- Ma, N. et al. (2015). Low temperature-induced DNA hypermethylation attenuates expression of RhAG, an AGAMOUS homolog, and increases petal number in rose (*Rosa hybrida*). *BMC Plant Biology* 15, 237. [doi:10.1186/s12870-015-0623-1](https://doi.org/10.1186/s12870-015-0623-1) `[Ma2015PetalNumber]`. (Earlier project notes cite this as *Plant Cell*; it is *BMC Plant Biology*.)
- van Doorn, W. G. & van Meeteren, U. (2003). Flower opening and closure: a review. *Journal of Experimental Botany* 54(389), 1801–1812. [doi:10.1093/jxb/erg213](https://doi.org/10.1093/jxb/erg213) `[vanDoorn2003FlowerOpening]`
- van Doorn, W. G. & Kamdee, C. (2014). Flower opening and closure: an update. *Journal of Experimental Botany*. [doi:10.1093/jxb/eru327](https://doi.org/10.1093/jxb/eru327) `[vanDoorn2014FlowerOpening]`
- Fu, J. et al. (2020). Transcriptomic analysis of flower opening response to relatively low temperatures in *Osmanthus fragrans*. *BMC Plant Biology* 20, 337. [doi:10.1186/s12870-020-02549-3](https://doi.org/10.1186/s12870-020-02549-3) `[Fu2020Osmanthus]`
- Li, L. et al. (2015). Gerbera ray petal growth and hormones. *Frontiers in Plant Science* 6, 168. [doi:10.3389/fpls.2015.00168](https://doi.org/10.3389/fpls.2015.00168) `[Li2015Gerbera]`. Title and authors still to be checked.
- Not yet checked, so not in the `.bib`: Wood, W. M. L. (1953). Thermonasty in tulip and crocus flowers. *Journal of Experimental Botany* 4, 65.

## Generative methods

- Wolfram, S. (1983). Statistical mechanics of cellular automata. *Reviews of Modern Physics* 55, 601. [doi:10.1103/RevModPhys.55.601](https://doi.org/10.1103/RevModPhys.55.601) `[Wolfram1983CA]`. Background for the bud automaton.
- May, R. M. (1976). Simple mathematical models with very complicated dynamics. *Nature* 261(5560), 459–467. [doi:10.1038/261459a0](https://doi.org/10.1038/261459a0) `[May1976Logistic]`. The logistic map, period doubling and chaos (margin instability, planned colour stage).
- Prusinkiewicz, P. & Lindenmayer, A. (1990). *The Algorithmic Beauty of Plants*. Springer-Verlag, New York. ISBN 978-0-387-97297-8. [Free PDF](https://algorithmicbotany.org/papers/abop/abop.pdf) `[Prusinkiewicz1990ABOP]`. Chapter 4 covers phyllotaxis.
- Fowler, D. R., Prusinkiewicz, P. & Battjes, J. (1992). A collision-based model of spiral phyllotaxis. *Proceedings of SIGGRAPH '92, Computer Graphics* 26(2), 361–368. [PDF](https://www.algorithmicbotany.org/papers/phyllo.sig92.pdf) `[Fowler1992Phyllotaxis]`. For the golden-angle placement in `docs/sections/future.tex`.

The per-flower Markov chain and the AR(1) noise are standard constructions and cite no single source yet. Add a textbook if the docs start to depend on specific results.

## Numerical building blocks

- Bitzek, E., Koskinen, P., Gähler, F., Moseler, M. & Gumbsch, P. (2006). Structural relaxation made simple. *Physical Review Letters* 97, 170201. [doi:10.1103/PhysRevLett.97.170201](https://doi.org/10.1103/PhysRevLett.97.170201) `[Bitzek2006FIRE]`. FIRE, used to relax the bud and the opening.
- Lévy, B., Petitjean, S., Ray, N. & Maillot, J. (2002). Least squares conformal maps for automatic texture atlas generation. *ACM Transactions on Graphics* 21(3), 362–371. [doi:10.1145/566654.566590](https://doi.org/10.1145/566654.566590) `[Levy2002LSCM]`. Flattening CT petals.
- O'Neill, M. E. (2014). PCG: a family of simple fast space-efficient statistically good algorithms for random number generation. Tech. report HMC-CS-2014-0905, Harvey Mudd College. [pcg-random.org](https://www.pcg-random.org/paper.html) `[ONeill2014PCG]`
- Steele, G. L., Jr., Lea, D. & Flood, C. H. (2014). Fast splittable pseudorandom number generators. OOPSLA 2014. `[Steele2014SplitMix]`. SplitMix64 seeding.
- Catmull, E. & Rom, R. A class of local interpolating splines. In *Computer Aided Geometric Design*, 317–326. `[Catmull1974Splines]`. Petal sheet interpolation (editors, publisher and year still to be checked).
