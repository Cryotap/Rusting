package dev.rusting;

/**
 * What the chat translator downloads, and the SHA-256 each file must have.
 * Models are Mozilla's Firefox translation models (MPL 2.0); the engine is the
 * one built by .github/workflows/engine.yml.
 */
final class Pins {
    static final String MODELS = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/";
    static final String ENGINES = "https://github.com/Cryotap/Rusting/releases/download/engine-1/";

    /** system, sha256, bytes */
    static final String ENGINE = """
            linux-x86_64 f02f1753f72f4c767ad34d9caf19f26afcfb73c6f846f679ebc0becb7d10223e 11939448
            macos-x86_64 f3df5317ffc0abc830a310dae7d4cd1fca3143344f30447109a82ff6643ac40c 10464976
            windows-x86_64 3c67260c3ff704442396ccd558a87e4d6b1e688af300dfc92887f513ca3c3216 10370048
            """;

    /** language, part, sha256, bytes, path */
    static final String FILES = """
            es model 54247f1e057180bca1d404dfd5c12836f65bc96cef7af98e59e55acb8bd093b1 23288494 models/es-en/retrain_hr_HbNjJ60BTwmVTbhfFxuduA/exported/model.esen.intgemm.alphas.bin.gz
            es vocab 1658b529b8858cf2e1e8cef2c4e2d69654d77b5f714ac52205864b336dfeb3ee 409312 models/es-en/retrain_hr_HbNjJ60BTwmVTbhfFxuduA/exported/vocab.esen.spm.gz
            es lexicalShortlist 3d7856bfa3b12804bdc80f12fd828fd9062c462113ab73fbf87c5c3b68420813 2543246 models/es-en/retrain_hr_HbNjJ60BTwmVTbhfFxuduA/exported/lex.50.50.esen.s2t.bin.gz
            fr model 06b1eeedd3944260d00a393d12ec7192490c5b7c930b97212faf4d5f5c90a2ee 23175075 models/fr-en/retrain_hr_EFgIftH_RrCyzl5gjemVNg/exported/model.fren.intgemm.alphas.bin.gz
            fr vocab 8d15b219ffd32327b4cabf0d94a05a4fecb8923a4f386badbcbe5e86ede453a7 409706 models/fr-en/retrain_hr_EFgIftH_RrCyzl5gjemVNg/exported/vocab.fren.spm.gz
            fr lexicalShortlist 395aa7767220e1bcfc085f2b2787ff98005d0075e55451f1e0832885e3d9642a 2649934 models/fr-en/retrain_hr_EFgIftH_RrCyzl5gjemVNg/exported/lex.50.50.fren.s2t.bin.gz
            de model 38b245bcfc23f6d61fd98a187436ea1320a38f41896df411b103df3e83f51681 22403755 models/de-en/retrain_hr2_WZOW24i4QJmIib61LeHfwg/exported/model.deen.intgemm.alphas.bin.gz
            de vocab 88dcd7fdbf20dc60837ce837244d0d55b20f7079f2cbd2ba8e63530632028310 413879 models/de-en/retrain_hr2_WZOW24i4QJmIib61LeHfwg/exported/vocab.deen.spm.gz
            de lexicalShortlist 231e9caf62e0e867775d5f4c1f4cfae21e37c70d9bf2bd628fa468aeeb2ba869 2626658 models/de-en/retrain_hr2_WZOW24i4QJmIib61LeHfwg/exported/lex.50.50.deen.s2t.bin.gz
            it model 0bc7221c2730723ac4477e8aa1d1d5bd0b9c3450cb8d006a6f86fe5da9129c27 23301774 models/it-en/retrain_hr_d1nPDwVeSD6t-HdtWA4xNg/exported/model.iten.intgemm.alphas.bin.gz
            it vocab df05fae498f519a828eb388cd08ec1b7205a8bcaf2405a5feb9f5e30c49a0977 407598 models/it-en/retrain_hr_d1nPDwVeSD6t-HdtWA4xNg/exported/vocab.iten.spm.gz
            it lexicalShortlist 504877085b31edfa3d31a1918a9a42c20fcbf85ff018caf46c54641db5538e62 2532929 models/it-en/retrain_hr_d1nPDwVeSD6t-HdtWA4xNg/exported/lex.50.50.iten.s2t.bin.gz
            pt model f2d2bb46d452cef561d35504bd198fa6c6ffc47187ee987406a2ac05d9c3935f 22700409 models/pt-en/retrain_hr_drxrs5bGSsOWvfK9lyZISw/exported/model.pten.intgemm.alphas.bin.gz
            pt vocab 28c9eb4fb13f8eb661f6bb098560a1bf368d25ff890275028ea9d4f3f97b0416 408686 models/pt-en/retrain_hr_drxrs5bGSsOWvfK9lyZISw/exported/vocab.pten.spm.gz
            pt lexicalShortlist b31185389533a97177cbf68ea756b78bfbaa24d31a865d72c6ed203fa414b2f6 2487847 models/pt-en/retrain_hr_drxrs5bGSsOWvfK9lyZISw/exported/lex.50.50.pten.s2t.bin.gz
            nl model ed02d0f965fa78335a7ef326337267c04c5c444a7261ab4cdeb82fcfbb67d617 22647743 models/nl-en/retrain_hr_JbTCb42HREGvK8d6aOCjFQ/exported/model.nlen.intgemm.alphas.bin.gz
            nl vocab 12c2bb8bf4d7b39cba7dc1b3eb16232ea29f1325e963eb9a29d7cc886c306599 410222 models/nl-en/retrain_hr_JbTCb42HREGvK8d6aOCjFQ/exported/vocab.nlen.spm.gz
            nl lexicalShortlist ddc7811550e820a081353556f5b5bfdc907251a20850e945bfc887bcd28f8c56 2616098 models/nl-en/retrain_hr_JbTCb42HREGvK8d6aOCjFQ/exported/lex.50.50.nlen.s2t.bin.gz
            pl model 7f37aa5e065581c02fbd5fd4f3862a714944e223055edafe23095a68f3a49a76 22630393 models/pl-en/retrain_hr_HLLa6ZwsSomB0kyBr7Iz6w/exported/model.plen.intgemm.alphas.bin.gz
            pl vocab 90f3d5a707eb8b221ab4139de6146e4741ab3196fbadf4562b03d727a0f8b822 413194 models/pl-en/retrain_hr_HLLa6ZwsSomB0kyBr7Iz6w/exported/vocab.plen.spm.gz
            pl lexicalShortlist 7ad8ce0f56b7537a82e7e522a48ea440395a909c547621934cf70daa1c543c36 2489764 models/pl-en/retrain_hr_HLLa6ZwsSomB0kyBr7Iz6w/exported/lex.50.50.plen.s2t.bin.gz
            ru model 4a8a7b9b07c9e06a167ec5bf2542528817321516db4edf614fda45011fa8e5d1 12613599 models/ru-en/spring-2024_QrcdYgbwS7e7xbhtOSdoNQ/exported/model.ruen.intgemm.alphas.bin.gz
            ru vocab cd70b828e99e4d0c79d48cd56d8579d656c87c1db20bf88883da3085dcbfef75 419860 models/ru-en/spring-2024_QrcdYgbwS7e7xbhtOSdoNQ/exported/vocab.ruen.spm.gz
            ru lexicalShortlist 6524f5c898f1fef52992bd2565a6d4acfafb6a4e8dcd6aef237bd888239418a0 1962008 models/ru-en/spring-2024_QrcdYgbwS7e7xbhtOSdoNQ/exported/lex.50.50.ruen.s2t.bin.gz
            uk model 7cbdd1d664b22e757320ba47f79c7f658d3a581383e1f73868fce83b3fcad3d1 12677432 models/uk-en/spring-2024_WEPBsc-zQWSDn34b5KFscw/exported/model.uken.intgemm.alphas.bin.gz
            uk vocab 7dbbba94effd24a118ade251686c0cea991217c29123362b36f56ea5f2de6362 415266 models/uk-en/spring-2024_WEPBsc-zQWSDn34b5KFscw/exported/vocab.uken.spm.gz
            uk lexicalShortlist 86af22d2c43268f87fc5b5ba32485d25defceba5ed38195b27e6c25c44c07ab9 1790588 models/uk-en/spring-2024_WEPBsc-zQWSDn34b5KFscw/exported/lex.50.50.uken.s2t.bin.gz
            tr model 0939c2d12325a2f80a92d3c3ddaf718510837d03ee59303aa963b179368ec68a 12362908 models/tr-en/statmt_xxxxxxxxRxSxxxxxxxxxxA/exported/model.tren.intgemm.alphas.bin.gz
            tr vocab dfa22c3d15a6bdfb7765edc9e42c77daff8597a9ebe088fe886094ff0baeaef1 409060 models/tr-en/statmt_xxxxxxxxRxSxxxxxxxxxxA/exported/vocab.tren.spm.gz
            tr lexicalShortlist e06304247fc4dfd55fcab21bfc9656a28f81fcf8efb2ccb0a5796b296bfeac1b 2470683 models/tr-en/statmt_xxxxxxxxRxSxxxxxxxxxxA/exported/lex.50.50.tren.s2t.bin.gz
            cs model b3a43eedf9ed1dc250ea44aaea3740c9e032a606eaae0e80ae5702f418b056f3 22830296 models/cs-en/retrain_hr_EwWhUov8TP6D_oolATvbUA/exported/model.csen.intgemm.alphas.bin.gz
            cs vocab 6c35be6ead9eddbc2c2bda2a059c9cb91690314c15139b347d8e1f79a318f973 412691 models/cs-en/retrain_hr_EwWhUov8TP6D_oolATvbUA/exported/vocab.csen.spm.gz
            cs lexicalShortlist ab2d7fdd47fab92bf27b80cdb32d5ec6820f784127e7c0d080ffe8005a6b58cc 2493702 models/cs-en/retrain_hr_EwWhUov8TP6D_oolATvbUA/exported/lex.50.50.csen.s2t.bin.gz
            sv model 5a5351596bc22c517908628924ac63bec5f81e7225c62bf6e42bb7c66cb41987 12847259 models/sv-en/spring-2024_ObaRXwXeSW6HA_-J5_dE-g/exported/model.sven.intgemm.alphas.bin.gz
            sv vocab 75c1784afa8d4b94d2f6ce064fb2facc2044c3cedfc0fbe25acd85f32b06589e 397625 models/sv-en/spring-2024_ObaRXwXeSW6HA_-J5_dE-g/exported/vocab.sven.spm.gz
            sv lexicalShortlist aedabe4633446cf85b3e2ecc4139b88efed4c5a39b41d2f0d0bb99494c6b950c 2165215 models/sv-en/spring-2024_ObaRXwXeSW6HA_-J5_dE-g/exported/lex.50.50.sven.s2t.bin.gz
            da model 483abf1ae01a79f3231f22b5c0aa44b8696fa0d5527801c7588a07ae2700836e 12525769 models/da-en/spring-2024_U1vVpsWWT-K4L9pRfP1K1g/exported/model.daen.intgemm.alphas.bin.gz
            da vocab b0055ebdf5291b666c33f15ef41abba6820c09703fff7f6b1fc2726fa10ede73 399344 models/da-en/spring-2024_U1vVpsWWT-K4L9pRfP1K1g/exported/vocab.daen.spm.gz
            da lexicalShortlist ab1656c067409541b3bdffd2878f3201ba51de70a42520da870de687ed37c0b8 2170970 models/da-en/spring-2024_U1vVpsWWT-K4L9pRfP1K1g/exported/lex.50.50.daen.s2t.bin.gz
            nb model 61d94f5f3a514f6b54fa488f0de97ca8edea40509eab8bbfd3f25ba565353874 13193689 models/nb-en/h1-2025_YKogHXi6Q4es3P7fEWEaBw/exported/model.nben.intgemm.alphas.bin.gz
            nb vocab 0801a124577a9f303084ac70c25513bbecf9e478d81493b97c0a8186a769e196 409135 models/nb-en/h1-2025_YKogHXi6Q4es3P7fEWEaBw/exported/vocab.nben.spm.gz
            nb lexicalShortlist 0b80d2283d85c453f02e5ec63488359247f3e47669ff2a5d01c9bebf54df20eb 2308582 models/nb-en/h1-2025_YKogHXi6Q4es3P7fEWEaBw/exported/lex.50.50.nben.s2t.bin.gz
            fi model 76a66ef31861fa6d3abf55f960165cb6b3dbffad8fc6371e1965dd4ec33a7bf5 22935246 models/fi-en/retrain_hr_C7-zSzS7Tm6zkOfVP7k0Gw/exported/model.fien.intgemm.alphas.bin.gz
            fi vocab 520424fc428c6465d64a9d48c0d14cc7bc6565a172bf9edf9220f6c62219e479 414280 models/fi-en/retrain_hr_C7-zSzS7Tm6zkOfVP7k0Gw/exported/vocab.fien.spm.gz
            fi lexicalShortlist cfc9a2b2feeb41593e23291962bf274ba4d5400f395cbcfa1ed1c5b6eaa098a7 2580517 models/fi-en/retrain_hr_C7-zSzS7Tm6zkOfVP7k0Gw/exported/lex.50.50.fien.s2t.bin.gz
            ro model 217b5a3bf0aed1a2c9c47259159a4ec09fa673bf10049d23fe15902147e66785 12722200 models/ro-en/spring-2024_RwH0W_MDRK2BmZA6VzAmBg/exported/model.roen.intgemm.alphas.bin.gz
            ro vocab 0f7ce73533f0c8549d8498c67e2db7502654a462ed81de687ba666dc4cf64706 396717 models/ro-en/spring-2024_RwH0W_MDRK2BmZA6VzAmBg/exported/vocab.roen.spm.gz
            ro lexicalShortlist 3b3fdee9bb65fe9053c4a1a5ae2bdfe6a4c251a329bd49b45ea9af8864baf7ea 2159556 models/ro-en/spring-2024_RwH0W_MDRK2BmZA6VzAmBg/exported/lex.50.50.roen.s2t.bin.gz
            hu model f66a371ab2ba3316b438ae6430a6616469c5ecea307024a07af1205dfd5d716d 13181613 models/hu-en/andre_xxxxxxxxRxSxxxxxxxxxxA/exported/model.huen.intgemm.alphas.bin.gz
            hu vocab 97fca39ca82670f3dbb0d5e28a5476cd36a3556bbcced590e6e5de7687013dce 419908 models/hu-en/andre_xxxxxxxxRxSxxxxxxxxxxA/exported/vocab.huen.spm.gz
            hu lexicalShortlist 0e062d80c132f8cee111b85adbef9841f502f73be09b1b6596f31385dfcd0add 2778202 models/hu-en/andre_xxxxxxxxRxSxxxxxxxxxxA/exported/lex.50.50.huen.s2t.bin.gz
            el model 3a1d8af5cdf9ab4ace92dc988f496eb5d4e5c905834aa254b688c95a0fd5863f 12696541 models/el-en/spring-2024_RJucgx7LRMKB9E4oSSzdtA/exported/model.elen.intgemm.alphas.bin.gz
            el vocab 076f2f01f855b08870083c569bd264d22e5bee3c35d30a1d16f7c42ae0bfc50f 419174 models/el-en/spring-2024_RJucgx7LRMKB9E4oSSzdtA/exported/vocab.elen.spm.gz
            el lexicalShortlist eef43a7471758df2a43f505e5670f3509093ab6a0742a3110d873047cc0913af 1851246 models/el-en/spring-2024_RJucgx7LRMKB9E4oSSzdtA/exported/lex.50.50.elen.s2t.bin.gz
            ja model ae56ffbb5556d8e4240b2f208a7c7a2449a4b627ac9d673981ed29eaadaab79d 32577435 models/ja-en/cjk_retrain_base-memory_NLRJLD_pQFyrvgKtbie2nA/exported/model.jaen.intgemm.alphas.bin.gz
            ja vocab 12d693f5055525d5cc1e133c8c1b8ed787c77b9bb797400d9a14382ac69c1236 746616 models/ja-en/cjk_retrain_base-memory_NLRJLD_pQFyrvgKtbie2nA/exported/vocab.jaen.spm.gz
            ja lexicalShortlist 438152f5ccd982edb43e88ef51305e3ae7c7b66ee5c20a8fa425e9f1822f9b9b 4819610 models/ja-en/cjk_retrain_base-memory_NLRJLD_pQFyrvgKtbie2nA/exported/lex.50.50.jaen.s2t.bin.gz
            ko model 1fa9af76c6a954fce14243d698c02edea38b74b1f3d149ca6a4d7f8f88ba1b92 32152814 models/ko-en/cjk_retrain_base-memory_QgYNtG3BTzKBFSV1wl06Pg/exported/model.koen.intgemm.alphas.bin.gz
            ko vocab 3b17fba7f58bde82f4ebd7ea0f51fa96fc22c8c5c20a4e905e0498f6da0ca46c 706864 models/ko-en/cjk_retrain_base-memory_QgYNtG3BTzKBFSV1wl06Pg/exported/vocab.koen.spm.gz
            ko lexicalShortlist 92d595d9e7cab334cf4560c4f66d0439bc4b9aeb644852f4eb280ccaf9aed587 4381854 models/ko-en/cjk_retrain_base-memory_QgYNtG3BTzKBFSV1wl06Pg/exported/lex.50.50.koen.s2t.bin.gz
            zh model c430e24baad44b8e4f725458e2454aec8a760faefbd0a4592c80f114b051f692 32726806 models/zh-en/cjk_retrain_base-memory_cNY_yaJCStGwnTeXgW8A5w/exported/model.zhen.intgemm.alphas.bin.gz
            zh vocab 244ac04cd4e2126852fc6f697b2aa1e04acad4492c5ec8b37453974f33f88183 738862 models/zh-en/cjk_retrain_base-memory_cNY_yaJCStGwnTeXgW8A5w/exported/vocab.zhen.spm.gz
            zh lexicalShortlist 216b4f87e61c89741114fa36b3cf01fb1e3a32cf0eb97bf1cb2f992951e8691b 4822158 models/zh-en/cjk_retrain_base-memory_cNY_yaJCStGwnTeXgW8A5w/exported/lex.50.50.zhen.s2t.bin.gz
            ar model 31e032a402a8463a1e19c8e355529f73c0732926b22b1eadc8bade39ecc23a80 23224456 models/ar-en/retrain_base-memory_X9fDxFreTOCslPKzb1CXTg/exported/model.aren.intgemm.alphas.bin.gz
            ar vocab c379c52857c2f0886ae52a255ac770e5992524782ee20bb0966deca079e9595f 416700 models/ar-en/retrain_base-memory_X9fDxFreTOCslPKzb1CXTg/exported/vocab.aren.spm.gz
            ar lexicalShortlist 59335a02934f19f5e9bf171de9db8b73b5e95a69dce03a7d2fe6e9e43e3f849e 2259861 models/ar-en/retrain_base-memory_X9fDxFreTOCslPKzb1CXTg/exported/lex.50.50.aren.s2t.bin.gz
            hi model d30d257188bec64fceeb37483a6be8c54f1246583ad4e4f99dda174b630afeb3 12752013 models/hi-en/h1-2025_IcUQD-GbSJWB6WV08oDoEw/exported/model.hien.intgemm.alphas.bin.gz
            hi vocab 7554161ff543abf09200b4feec83328259b0acb0e58003d834ad43bac47f6124 430096 models/hi-en/h1-2025_IcUQD-GbSJWB6WV08oDoEw/exported/vocab.hien.spm.gz
            hi lexicalShortlist 9647fd7a38db4bafa549f73bf34cabd5a415cd34f3acd7212fced93f163dbd49 2319675 models/hi-en/h1-2025_IcUQD-GbSJWB6WV08oDoEw/exported/lex.50.50.hien.s2t.bin.gz
            id model 625c237e7d1cdc12b0d9e2e666c0d3b674e13d50461268467aaa0b78c2cc5d93 13010657 models/id-en/spring-2024_Yl0wXq-iQE6G9PpA3AQfcg/exported/model.iden.intgemm.alphas.bin.gz
            id vocab 74daf618f0c78d508fda867f30983e9e5679a4e21c4cd42f5dcd5e501448f48e 379859 models/id-en/spring-2024_Yl0wXq-iQE6G9PpA3AQfcg/exported/vocab.iden.spm.gz
            id lexicalShortlist 029091e65df311e17c7e5a199505372dc3892937046b918ac18695aede08e344 1818222 models/id-en/spring-2024_Yl0wXq-iQE6G9PpA3AQfcg/exported/lex.50.50.iden.s2t.bin.gz
            vi model 30239a051e58cbc0f8e256b46b9234a2a59b714bb09c091897f92786942e9861 12914609 models/vi-en/spring-2024_Nc0SHbrgQaiFt4_FmKBXOA/exported/model.vien.intgemm.alphas.bin.gz
            vi vocab cb532c07aeeb22e22f1319b0cff91659e7e8a8bbfd67b18f1eb513d277368474 375643 models/vi-en/spring-2024_Nc0SHbrgQaiFt4_FmKBXOA/exported/vocab.vien.spm.gz
            vi lexicalShortlist 46a1a63af1fc0828e34ee23a2b2bc3daecf8ea30681a1b21dcb2461c61d1076f 1887658 models/vi-en/spring-2024_Nc0SHbrgQaiFt4_FmKBXOA/exported/lex.50.50.vien.s2t.bin.gz
            """;
}
