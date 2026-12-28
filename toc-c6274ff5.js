// Populate the sidebar
//
// This is a script, and not included directly in the page, to control the total size of the book.
// The TOC contains an entry for each page, so if each page includes a copy of the TOC,
// the total size of the page becomes O(n**2).
class MDBookSidebarScrollbox extends HTMLElement {
    constructor() {
        super();
    }
    connectedCallback() {
        this.innerHTML = '<ol class="chapter"><li class="chapter-item expanded "><span class="chapter-link-wrapper"><a href="index.html">Introduction</a></span></li><li class="chapter-item expanded "><span class="chapter-link-wrapper"><a href="user/index.html"><strong aria-hidden="true">1.</strong> User Documentation</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/get-started/index.html"><strong aria-hidden="true">1.1.</strong> Getting Started</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/get-started/install.html"><strong aria-hidden="true">1.1.1.</strong> Install</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/get-started/hello-world.html"><strong aria-hidden="true">1.1.2.</strong> Hello, World</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/get-started/first-project.html"><strong aria-hidden="true">1.1.3.</strong> Your First Project</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/index.html"><strong aria-hidden="true">1.2.</strong> Language Guide</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/source-files.html"><strong aria-hidden="true">1.2.1.</strong> Source Files</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/variables.html"><strong aria-hidden="true">1.2.2.</strong> Variables</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/basic-types.html"><strong aria-hidden="true">1.2.3.</strong> Basic Types</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/text.html"><strong aria-hidden="true">1.2.4.</strong> Text</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/time.html"><strong aria-hidden="true">1.2.5.</strong> Time and Date</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/composite-types.html"><strong aria-hidden="true">1.2.6.</strong> Arrays, Structs and Enumerations</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/expressions.html"><strong aria-hidden="true">1.2.7.</strong> Expressions and Operators</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/control-flow.html"><strong aria-hidden="true">1.2.8.</strong> Control Flow</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/functions.html"><strong aria-hidden="true">1.2.9.</strong> Functions</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/function-blocks.html"><strong aria-hidden="true">1.2.10.</strong> Function Blocks and Programs</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/methods-and-properties.html"><strong aria-hidden="true">1.2.11.</strong> Methods and Properties</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/inheritance.html"><strong aria-hidden="true">1.2.12.</strong> Inheritance and Interfaces</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/generics.html"><strong aria-hidden="true">1.2.13.</strong> Generic Functions</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/pointers.html"><strong aria-hidden="true">1.2.14.</strong> Pointers and References</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/hardware-access.html"><strong aria-hidden="true">1.2.15.</strong> Direct and Hardware Access</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/language/cfc.html"><strong aria-hidden="true">1.2.16.</strong> Graphical Programs</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/building/index.html"><strong aria-hidden="true">1.3.</strong> Building</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/building/compiling.html"><strong aria-hidden="true">1.3.1.</strong> Compiling</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/building/linking.html"><strong aria-hidden="true">1.3.2.</strong> Linking and Libraries</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/building/diagnostics.html"><strong aria-hidden="true">1.3.3.</strong> Diagnostics</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/building/debugging.html"><strong aria-hidden="true">1.3.4.</strong> Debug Information</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/interop/index.html"><strong aria-hidden="true">1.4.</strong> Interoperability</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/interop/calling-c.html"><strong aria-hidden="true">1.4.1.</strong> Calling C</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/interop/c-interface.html"><strong aria-hidden="true">1.4.2.</strong> The C Interface</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/interop/headers.html"><strong aria-hidden="true">1.4.3.</strong> Generating Headers</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/interop/api-guidelines.html"><strong aria-hidden="true">1.4.4.</strong> API Guidelines</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/index.html"><strong aria-hidden="true">1.5.</strong> Reference</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/command-line.html"><strong aria-hidden="true">1.5.1.</strong> Command Line</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/project-file.html"><strong aria-hidden="true">1.5.2.</strong> Project File</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/standard-library.html"><strong aria-hidden="true">1.5.3.</strong> Standard Library</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/built-in-functions.html"><strong aria-hidden="true">1.5.4.</strong> Built-in Functions</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.html"><strong aria-hidden="true">1.5.5.</strong> Error Codes</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E001.html"><strong aria-hidden="true">1.5.5.1.</strong> E001</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E002.html"><strong aria-hidden="true">1.5.5.2.</strong> E002</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E003.html"><strong aria-hidden="true">1.5.5.3.</strong> E003</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E004.html"><strong aria-hidden="true">1.5.5.4.</strong> E004</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E005.html"><strong aria-hidden="true">1.5.5.5.</strong> E005</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E006.html"><strong aria-hidden="true">1.5.5.6.</strong> E006</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E007.html"><strong aria-hidden="true">1.5.5.7.</strong> E007</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E008.html"><strong aria-hidden="true">1.5.5.8.</strong> E008</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E009.html"><strong aria-hidden="true">1.5.5.9.</strong> E009</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E010.html"><strong aria-hidden="true">1.5.5.10.</strong> E010</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E011.html"><strong aria-hidden="true">1.5.5.11.</strong> E011</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E012.html"><strong aria-hidden="true">1.5.5.12.</strong> E012</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E013.html"><strong aria-hidden="true">1.5.5.13.</strong> E013</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E014.html"><strong aria-hidden="true">1.5.5.14.</strong> E014</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E015.html"><strong aria-hidden="true">1.5.5.15.</strong> E015</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E016.html"><strong aria-hidden="true">1.5.5.16.</strong> E016</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E017.html"><strong aria-hidden="true">1.5.5.17.</strong> E017</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E018.html"><strong aria-hidden="true">1.5.5.18.</strong> E018</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E019.html"><strong aria-hidden="true">1.5.5.19.</strong> E019</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E020.html"><strong aria-hidden="true">1.5.5.20.</strong> E020</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E021.html"><strong aria-hidden="true">1.5.5.21.</strong> E021</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E022.html"><strong aria-hidden="true">1.5.5.22.</strong> E022</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E023.html"><strong aria-hidden="true">1.5.5.23.</strong> E023</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E024.html"><strong aria-hidden="true">1.5.5.24.</strong> E024</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E025.html"><strong aria-hidden="true">1.5.5.25.</strong> E025</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E026.html"><strong aria-hidden="true">1.5.5.26.</strong> E026</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E027.html"><strong aria-hidden="true">1.5.5.27.</strong> E027</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E028.html"><strong aria-hidden="true">1.5.5.28.</strong> E028</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E029.html"><strong aria-hidden="true">1.5.5.29.</strong> E029</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E030.html"><strong aria-hidden="true">1.5.5.30.</strong> E030</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E031.html"><strong aria-hidden="true">1.5.5.31.</strong> E031</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E032.html"><strong aria-hidden="true">1.5.5.32.</strong> E032</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E033.html"><strong aria-hidden="true">1.5.5.33.</strong> E033</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E034.html"><strong aria-hidden="true">1.5.5.34.</strong> E034</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E035.html"><strong aria-hidden="true">1.5.5.35.</strong> E035</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E036.html"><strong aria-hidden="true">1.5.5.36.</strong> E036</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E037.html"><strong aria-hidden="true">1.5.5.37.</strong> E037</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E038.html"><strong aria-hidden="true">1.5.5.38.</strong> E038</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E039.html"><strong aria-hidden="true">1.5.5.39.</strong> E039</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E040.html"><strong aria-hidden="true">1.5.5.40.</strong> E040</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E041.html"><strong aria-hidden="true">1.5.5.41.</strong> E041</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E042.html"><strong aria-hidden="true">1.5.5.42.</strong> E042</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E043.html"><strong aria-hidden="true">1.5.5.43.</strong> E043</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E044.html"><strong aria-hidden="true">1.5.5.44.</strong> E044</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E045.html"><strong aria-hidden="true">1.5.5.45.</strong> E045</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E046.html"><strong aria-hidden="true">1.5.5.46.</strong> E046</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E047.html"><strong aria-hidden="true">1.5.5.47.</strong> E047</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E048.html"><strong aria-hidden="true">1.5.5.48.</strong> E048</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E049.html"><strong aria-hidden="true">1.5.5.49.</strong> E049</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E050.html"><strong aria-hidden="true">1.5.5.50.</strong> E050</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E051.html"><strong aria-hidden="true">1.5.5.51.</strong> E051</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E052.html"><strong aria-hidden="true">1.5.5.52.</strong> E052</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E053.html"><strong aria-hidden="true">1.5.5.53.</strong> E053</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E054.html"><strong aria-hidden="true">1.5.5.54.</strong> E054</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E055.html"><strong aria-hidden="true">1.5.5.55.</strong> E055</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E056.html"><strong aria-hidden="true">1.5.5.56.</strong> E056</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E057.html"><strong aria-hidden="true">1.5.5.57.</strong> E057</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E058.html"><strong aria-hidden="true">1.5.5.58.</strong> E058</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E059.html"><strong aria-hidden="true">1.5.5.59.</strong> E059</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E060.html"><strong aria-hidden="true">1.5.5.60.</strong> E060</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E061.html"><strong aria-hidden="true">1.5.5.61.</strong> E061</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E062.html"><strong aria-hidden="true">1.5.5.62.</strong> E062</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E063.html"><strong aria-hidden="true">1.5.5.63.</strong> E063</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E064.html"><strong aria-hidden="true">1.5.5.64.</strong> E064</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E065.html"><strong aria-hidden="true">1.5.5.65.</strong> E065</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E066.html"><strong aria-hidden="true">1.5.5.66.</strong> E066</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E067.html"><strong aria-hidden="true">1.5.5.67.</strong> E067</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E068.html"><strong aria-hidden="true">1.5.5.68.</strong> E068</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E069.html"><strong aria-hidden="true">1.5.5.69.</strong> E069</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E070.html"><strong aria-hidden="true">1.5.5.70.</strong> E070</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E071.html"><strong aria-hidden="true">1.5.5.71.</strong> E071</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E072.html"><strong aria-hidden="true">1.5.5.72.</strong> E072</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E073.html"><strong aria-hidden="true">1.5.5.73.</strong> E073</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E074.html"><strong aria-hidden="true">1.5.5.74.</strong> E074</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E075.html"><strong aria-hidden="true">1.5.5.75.</strong> E075</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E076.html"><strong aria-hidden="true">1.5.5.76.</strong> E076</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E077.html"><strong aria-hidden="true">1.5.5.77.</strong> E077</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E078.html"><strong aria-hidden="true">1.5.5.78.</strong> E078</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E079.html"><strong aria-hidden="true">1.5.5.79.</strong> E079</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E080.html"><strong aria-hidden="true">1.5.5.80.</strong> E080</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E081.html"><strong aria-hidden="true">1.5.5.81.</strong> E081</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E082.html"><strong aria-hidden="true">1.5.5.82.</strong> E082</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E083.html"><strong aria-hidden="true">1.5.5.83.</strong> E083</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E084.html"><strong aria-hidden="true">1.5.5.84.</strong> E084</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E085.html"><strong aria-hidden="true">1.5.5.85.</strong> E085</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E086.html"><strong aria-hidden="true">1.5.5.86.</strong> E086</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E087.html"><strong aria-hidden="true">1.5.5.87.</strong> E087</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E088.html"><strong aria-hidden="true">1.5.5.88.</strong> E088</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E089.html"><strong aria-hidden="true">1.5.5.89.</strong> E089</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E090.html"><strong aria-hidden="true">1.5.5.90.</strong> E090</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E091.html"><strong aria-hidden="true">1.5.5.91.</strong> E091</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E092.html"><strong aria-hidden="true">1.5.5.92.</strong> E092</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E093.html"><strong aria-hidden="true">1.5.5.93.</strong> E093</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E094.html"><strong aria-hidden="true">1.5.5.94.</strong> E094</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E095.html"><strong aria-hidden="true">1.5.5.95.</strong> E095</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E096.html"><strong aria-hidden="true">1.5.5.96.</strong> E096</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E097.html"><strong aria-hidden="true">1.5.5.97.</strong> E097</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E098.html"><strong aria-hidden="true">1.5.5.98.</strong> E098</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E099.html"><strong aria-hidden="true">1.5.5.99.</strong> E099</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E100.html"><strong aria-hidden="true">1.5.5.100.</strong> E100</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E101.html"><strong aria-hidden="true">1.5.5.101.</strong> E101</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E102.html"><strong aria-hidden="true">1.5.5.102.</strong> E102</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E103.html"><strong aria-hidden="true">1.5.5.103.</strong> E103</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E104.html"><strong aria-hidden="true">1.5.5.104.</strong> E104</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E105.html"><strong aria-hidden="true">1.5.5.105.</strong> E105</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E106.html"><strong aria-hidden="true">1.5.5.106.</strong> E106</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E107.html"><strong aria-hidden="true">1.5.5.107.</strong> E107</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E108.html"><strong aria-hidden="true">1.5.5.108.</strong> E108</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E109.html"><strong aria-hidden="true">1.5.5.109.</strong> E109</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E110.html"><strong aria-hidden="true">1.5.5.110.</strong> E110</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E111.html"><strong aria-hidden="true">1.5.5.111.</strong> E111</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E112.html"><strong aria-hidden="true">1.5.5.112.</strong> E112</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E113.html"><strong aria-hidden="true">1.5.5.113.</strong> E113</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E114.html"><strong aria-hidden="true">1.5.5.114.</strong> E114</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E115.html"><strong aria-hidden="true">1.5.5.115.</strong> E115</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E116.html"><strong aria-hidden="true">1.5.5.116.</strong> E116</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E117.html"><strong aria-hidden="true">1.5.5.117.</strong> E117</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E118.html"><strong aria-hidden="true">1.5.5.118.</strong> E118</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E119.html"><strong aria-hidden="true">1.5.5.119.</strong> E119</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E120.html"><strong aria-hidden="true">1.5.5.120.</strong> E120</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E121.html"><strong aria-hidden="true">1.5.5.121.</strong> E121</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E122.html"><strong aria-hidden="true">1.5.5.122.</strong> E122</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E123.html"><strong aria-hidden="true">1.5.5.123.</strong> E123</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E124.html"><strong aria-hidden="true">1.5.5.124.</strong> E124</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E125.html"><strong aria-hidden="true">1.5.5.125.</strong> E125</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E126.html"><strong aria-hidden="true">1.5.5.126.</strong> E126</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E127.html"><strong aria-hidden="true">1.5.5.127.</strong> E127</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E128.html"><strong aria-hidden="true">1.5.5.128.</strong> E128</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E129.html"><strong aria-hidden="true">1.5.5.129.</strong> E129</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E130.html"><strong aria-hidden="true">1.5.5.130.</strong> E130</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E131.html"><strong aria-hidden="true">1.5.5.131.</strong> E131</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E132.html"><strong aria-hidden="true">1.5.5.132.</strong> E132</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E133.html"><strong aria-hidden="true">1.5.5.133.</strong> E133</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E134.html"><strong aria-hidden="true">1.5.5.134.</strong> E134</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E135.html"><strong aria-hidden="true">1.5.5.135.</strong> E135</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E136.html"><strong aria-hidden="true">1.5.5.136.</strong> E136</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E137.html"><strong aria-hidden="true">1.5.5.137.</strong> E137</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E138.html"><strong aria-hidden="true">1.5.5.138.</strong> E138</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E139.html"><strong aria-hidden="true">1.5.5.139.</strong> E139</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E140.html"><strong aria-hidden="true">1.5.5.140.</strong> E140</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E141.html"><strong aria-hidden="true">1.5.5.141.</strong> E141</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E142.html"><strong aria-hidden="true">1.5.5.142.</strong> E142</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E143.html"><strong aria-hidden="true">1.5.5.143.</strong> E143</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E144.html"><strong aria-hidden="true">1.5.5.144.</strong> E144</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E145.html"><strong aria-hidden="true">1.5.5.145.</strong> E145</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E146.html"><strong aria-hidden="true">1.5.5.146.</strong> E146</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E147.html"><strong aria-hidden="true">1.5.5.147.</strong> E147</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E148.html"><strong aria-hidden="true">1.5.5.148.</strong> E148</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E149.html"><strong aria-hidden="true">1.5.5.149.</strong> E149</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E150.html"><strong aria-hidden="true">1.5.5.150.</strong> E150</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E151.html"><strong aria-hidden="true">1.5.5.151.</strong> E151</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E152.html"><strong aria-hidden="true">1.5.5.152.</strong> E152</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E153.html"><strong aria-hidden="true">1.5.5.153.</strong> E153</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E154.html"><strong aria-hidden="true">1.5.5.154.</strong> E154</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E155.html"><strong aria-hidden="true">1.5.5.155.</strong> E155</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E156.html"><strong aria-hidden="true">1.5.5.156.</strong> E156</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E157.html"><strong aria-hidden="true">1.5.5.157.</strong> E157</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E158.html"><strong aria-hidden="true">1.5.5.158.</strong> E158</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E159.html"><strong aria-hidden="true">1.5.5.159.</strong> E159</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E160.html"><strong aria-hidden="true">1.5.5.160.</strong> E160</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E161.html"><strong aria-hidden="true">1.5.5.161.</strong> E161</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E162.html"><strong aria-hidden="true">1.5.5.162.</strong> E162</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E163.html"><strong aria-hidden="true">1.5.5.163.</strong> E163</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E164.html"><strong aria-hidden="true">1.5.5.164.</strong> E164</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E165.html"><strong aria-hidden="true">1.5.5.165.</strong> E165</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E166.html"><strong aria-hidden="true">1.5.5.166.</strong> E166</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="user/reference/error-codes.md/E167.html"><strong aria-hidden="true">1.5.5.167.</strong> E167</a></span></li></ol></li></ol></li></ol><li class="chapter-item expanded "><span class="chapter-link-wrapper"><a href="technical/overview.html"><strong aria-hidden="true">2.</strong> Technical Documentation</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/index.html"><strong aria-hidden="true">2.1.</strong> Pipeline</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/00-driver.html"><strong aria-hidden="true">2.1.1.</strong> Driver</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/01-lexer-parser.html"><strong aria-hidden="true">2.1.2.</strong> Lexer and Parser</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/02-index.html"><strong aria-hidden="true">2.1.3.</strong> Index</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/03-resolver.html"><strong aria-hidden="true">2.1.4.</strong> Resolver</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/04-validation.html"><strong aria-hidden="true">2.1.5.</strong> Validation</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/05-codegen.html"><strong aria-hidden="true">2.1.6.</strong> Codegen</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/pipeline/06-linker.html"><strong aria-hidden="true">2.1.7.</strong> Linker</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/index.html"><strong aria-hidden="true">2.2.</strong> Participants</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/00-cfc.html"><strong aria-hidden="true">2.2.1.</strong> CFC</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/01-loop-desugar.html"><strong aria-hidden="true">2.2.2.</strong> Loop Desugar</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/02-property.html"><strong aria-hidden="true">2.2.3.</strong> Property</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/03-polymorphism.html"><strong aria-hidden="true">2.2.4.</strong> Polymorphism</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/04-control-statements.html"><strong aria-hidden="true">2.2.5.</strong> Control Statements</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/05-reference-to-return.html"><strong aria-hidden="true">2.2.6.</strong> Reference To Return</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/06-init.html"><strong aria-hidden="true">2.2.7.</strong> Init</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/07-retain.html"><strong aria-hidden="true">2.2.8.</strong> Retain</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/08-generic.html"><strong aria-hidden="true">2.2.9.</strong> Generic</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/09-aggregate-return.html"><strong aria-hidden="true">2.2.10.</strong> Aggregate Return</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/10-inheritance.html"><strong aria-hidden="true">2.2.11.</strong> Inheritance</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/participants/11-array.html"><strong aria-hidden="true">2.2.12.</strong> Array</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/outputs/index.html"><strong aria-hidden="true">2.3.</strong> Outputs</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/outputs/00-header-generator.html"><strong aria-hidden="true">2.3.1.</strong> Header Generator</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/outputs/01-hardware-map.html"><strong aria-hidden="true">2.3.2.</strong> Hardware Map</a></span></li></ol><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/index.html"><strong aria-hidden="true">2.4.</strong> Internals</a><a class="chapter-fold-toggle"><div>❱</div></a></span><ol class="section"><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/00-pous.html"><strong aria-hidden="true">2.4.1.</strong> POUs</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/01-structs.html"><strong aria-hidden="true">2.4.2.</strong> Structs</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/02-arrays.html"><strong aria-hidden="true">2.4.3.</strong> Arrays</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/03-strings.html"><strong aria-hidden="true">2.4.4.</strong> Strings</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/04-enums.html"><strong aria-hidden="true">2.4.5.</strong> Enums</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/05-variable-length-arrays.html"><strong aria-hidden="true">2.4.6.</strong> Variable-Length Arrays</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/06-reference-expressions.html"><strong aria-hidden="true">2.4.7.</strong> Reference Expressions</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/07-initializers.html"><strong aria-hidden="true">2.4.8.</strong> Initializers</a></span></li><li class="chapter-item "><span class="chapter-link-wrapper"><a href="technical/internals/08-annotated-ast.html"><strong aria-hidden="true">2.4.9.</strong> Annotated AST</a></span></li></ol></li></ol></li></ol>';
        // Set the current, active page, and reveal it if it's hidden
        let current_page = document.location.href.toString().split('#')[0].split('?')[0];
        if (current_page.endsWith('/')) {
            current_page += 'index.html';
        }
        const links = Array.prototype.slice.call(this.querySelectorAll('a'));
        const l = links.length;
        for (let i = 0; i < l; ++i) {
            const link = links[i];
            const href = link.getAttribute('href');
            if (href && !href.startsWith('#') && !/^(?:[a-z+]+:)?\/\//.test(href)) {
                link.href = path_to_root + href;
            }
            // The 'index' page is supposed to alias the first chapter in the book.
            // Check both with and without the '.html' suffix to be robust against pretty URLs
            if (link.href.replace(/\.html$/, '') === current_page.replace(/\.html$/, '')
                || i === 0
                && path_to_root === ''
                && current_page.endsWith('/index.html')) {
                link.classList.add('active');
                let parent = link.parentElement;
                while (parent) {
                    if (parent.tagName === 'LI' && parent.classList.contains('chapter-item')) {
                        parent.classList.add('expanded');
                    }
                    parent = parent.parentElement;
                }
            }
        }
        // Track and set sidebar scroll position
        this.addEventListener('click', e => {
            if (e.target.tagName === 'A') {
                const clientRect = e.target.getBoundingClientRect();
                const sidebarRect = this.getBoundingClientRect();
                sessionStorage.setItem('sidebar-scroll-offset', clientRect.top - sidebarRect.top);
            }
        }, { passive: true });
        const sidebarScrollOffset = sessionStorage.getItem('sidebar-scroll-offset');
        sessionStorage.removeItem('sidebar-scroll-offset');
        if (sidebarScrollOffset !== null) {
            // preserve sidebar scroll position when navigating via links within sidebar
            const activeSection = this.querySelector('.active');
            if (activeSection) {
                const clientRect = activeSection.getBoundingClientRect();
                const sidebarRect = this.getBoundingClientRect();
                const currentOffset = clientRect.top - sidebarRect.top;
                this.scrollTop += currentOffset - parseFloat(sidebarScrollOffset);
            }
        } else {
            // scroll sidebar to current active section when navigating via
            // 'next/previous chapter' buttons
            const activeSection = document.querySelector('#mdbook-sidebar .active');
            if (activeSection) {
                activeSection.scrollIntoView({ block: 'center' });
            }
        }
        // Toggle buttons
        const sidebarAnchorToggles = document.querySelectorAll('.chapter-fold-toggle');
        function toggleSection(ev) {
            ev.currentTarget.parentElement.parentElement.classList.toggle('expanded');
        }
        Array.from(sidebarAnchorToggles).forEach(el => {
            el.addEventListener('click', toggleSection);
        });
    }
}
window.customElements.define('mdbook-sidebar-scrollbox', MDBookSidebarScrollbox);


// ---------------------------------------------------------------------------
// Support for dynamically adding headers to the sidebar.

(function() {
    // This is used to detect which direction the page has scrolled since the
    // last scroll event.
    let lastKnownScrollPosition = 0;
    // This is the threshold in px from the top of the screen where it will
    // consider a header the "current" header when scrolling down.
    const defaultDownThreshold = 150;
    // Same as defaultDownThreshold, except when scrolling up.
    const defaultUpThreshold = 300;
    // The threshold is a virtual horizontal line on the screen where it
    // considers the "current" header to be above the line. The threshold is
    // modified dynamically to handle headers that are near the bottom of the
    // screen, and to slightly offset the behavior when scrolling up vs down.
    let threshold = defaultDownThreshold;
    // This is used to disable updates while scrolling. This is needed when
    // clicking the header in the sidebar, which triggers a scroll event. It
    // is somewhat finicky to detect when the scroll has finished, so this
    // uses a relatively dumb system of disabling scroll updates for a short
    // time after the click.
    let disableScroll = false;
    // Array of header elements on the page.
    let headers;
    // Array of li elements that are initially collapsed headers in the sidebar.
    // I'm not sure why eslint seems to have a false positive here.
    // eslint-disable-next-line prefer-const
    let headerToggles = [];
    // This is a debugging tool for the threshold which you can enable in the console.
    let thresholdDebug = false;

    // Updates the threshold based on the scroll position.
    function updateThreshold() {
        const scrollTop = window.pageYOffset || document.documentElement.scrollTop;
        const windowHeight = window.innerHeight;
        const documentHeight = document.documentElement.scrollHeight;

        // The number of pixels below the viewport, at most documentHeight.
        // This is used to push the threshold down to the bottom of the page
        // as the user scrolls towards the bottom.
        const pixelsBelow = Math.max(0, documentHeight - (scrollTop + windowHeight));
        // The number of pixels above the viewport, at least defaultDownThreshold.
        // Similar to pixelsBelow, this is used to push the threshold back towards
        // the top when reaching the top of the page.
        const pixelsAbove = Math.max(0, defaultDownThreshold - scrollTop);
        // How much the threshold should be offset once it gets close to the
        // bottom of the page.
        const bottomAdd = Math.max(0, windowHeight - pixelsBelow - defaultDownThreshold);
        let adjustedBottomAdd = bottomAdd;

        // Adjusts bottomAdd for a small document. The calculation above
        // assumes the document is at least twice the windowheight in size. If
        // it is less than that, then bottomAdd needs to be shrunk
        // proportional to the difference in size.
        if (documentHeight < windowHeight * 2) {
            const maxPixelsBelow = documentHeight - windowHeight;
            const t = 1 - pixelsBelow / Math.max(1, maxPixelsBelow);
            const clamp = Math.max(0, Math.min(1, t));
            adjustedBottomAdd *= clamp;
        }

        let scrollingDown = true;
        if (scrollTop < lastKnownScrollPosition) {
            scrollingDown = false;
        }

        if (scrollingDown) {
            // When scrolling down, move the threshold up towards the default
            // downwards threshold position. If near the bottom of the page,
            // adjustedBottomAdd will offset the threshold towards the bottom
            // of the page.
            const amountScrolledDown = scrollTop - lastKnownScrollPosition;
            const adjustedDefault = defaultDownThreshold + adjustedBottomAdd;
            threshold = Math.max(adjustedDefault, threshold - amountScrolledDown);
        } else {
            // When scrolling up, move the threshold down towards the default
            // upwards threshold position. If near the bottom of the page,
            // quickly transition the threshold back up where it normally
            // belongs.
            const amountScrolledUp = lastKnownScrollPosition - scrollTop;
            const adjustedDefault = defaultUpThreshold - pixelsAbove
                + Math.max(0, adjustedBottomAdd - defaultDownThreshold);
            threshold = Math.min(adjustedDefault, threshold + amountScrolledUp);
        }

        if (documentHeight <= windowHeight) {
            threshold = 0;
        }

        if (thresholdDebug) {
            const id = 'mdbook-threshold-debug-data';
            let data = document.getElementById(id);
            if (data === null) {
                data = document.createElement('div');
                data.id = id;
                data.style.cssText = `
                    position: fixed;
                    top: 50px;
                    right: 10px;
                    background-color: 0xeeeeee;
                    z-index: 9999;
                    pointer-events: none;
                `;
                document.body.appendChild(data);
            }
            data.innerHTML = `
                <table>
                  <tr><td>documentHeight</td><td>${documentHeight.toFixed(1)}</td></tr>
                  <tr><td>windowHeight</td><td>${windowHeight.toFixed(1)}</td></tr>
                  <tr><td>scrollTop</td><td>${scrollTop.toFixed(1)}</td></tr>
                  <tr><td>pixelsAbove</td><td>${pixelsAbove.toFixed(1)}</td></tr>
                  <tr><td>pixelsBelow</td><td>${pixelsBelow.toFixed(1)}</td></tr>
                  <tr><td>bottomAdd</td><td>${bottomAdd.toFixed(1)}</td></tr>
                  <tr><td>adjustedBottomAdd</td><td>${adjustedBottomAdd.toFixed(1)}</td></tr>
                  <tr><td>scrollingDown</td><td>${scrollingDown}</td></tr>
                  <tr><td>threshold</td><td>${threshold.toFixed(1)}</td></tr>
                </table>
            `;
            drawDebugLine();
        }

        lastKnownScrollPosition = scrollTop;
    }

    function drawDebugLine() {
        if (!document.body) {
            return;
        }
        const id = 'mdbook-threshold-debug-line';
        const existingLine = document.getElementById(id);
        if (existingLine) {
            existingLine.remove();
        }
        const line = document.createElement('div');
        line.id = id;
        line.style.cssText = `
            position: fixed;
            top: ${threshold}px;
            left: 0;
            width: 100vw;
            height: 2px;
            background-color: red;
            z-index: 9999;
            pointer-events: none;
        `;
        document.body.appendChild(line);
    }

    function mdbookEnableThresholdDebug() {
        thresholdDebug = true;
        updateThreshold();
        drawDebugLine();
    }

    window.mdbookEnableThresholdDebug = mdbookEnableThresholdDebug;

    // Updates which headers in the sidebar should be expanded. If the current
    // header is inside a collapsed group, then it, and all its parents should
    // be expanded.
    function updateHeaderExpanded(currentA) {
        // Add expanded to all header-item li ancestors.
        let current = currentA.parentElement;
        while (current) {
            if (current.tagName === 'LI' && current.classList.contains('header-item')) {
                current.classList.add('expanded');
            }
            current = current.parentElement;
        }
    }

    // Updates which header is marked as the "current" header in the sidebar.
    // This is done with a virtual Y threshold, where headers at or below
    // that line will be considered the current one.
    function updateCurrentHeader() {
        if (!headers || !headers.length) {
            return;
        }

        // Reset the classes, which will be rebuilt below.
        const els = document.getElementsByClassName('current-header');
        for (const el of els) {
            el.classList.remove('current-header');
        }
        for (const toggle of headerToggles) {
            toggle.classList.remove('expanded');
        }

        // Find the last header that is above the threshold.
        let lastHeader = null;
        for (const header of headers) {
            const rect = header.getBoundingClientRect();
            if (rect.top <= threshold) {
                lastHeader = header;
            } else {
                break;
            }
        }
        if (lastHeader === null) {
            lastHeader = headers[0];
            const rect = lastHeader.getBoundingClientRect();
            const windowHeight = window.innerHeight;
            if (rect.top >= windowHeight) {
                return;
            }
        }

        // Get the anchor in the summary.
        const href = '#' + lastHeader.id;
        const a = [...document.querySelectorAll('.header-in-summary')]
            .find(element => element.getAttribute('href') === href);
        if (!a) {
            return;
        }

        a.classList.add('current-header');

        updateHeaderExpanded(a);
    }

    // Updates which header is "current" based on the threshold line.
    function reloadCurrentHeader() {
        if (disableScroll) {
            return;
        }
        updateThreshold();
        updateCurrentHeader();
    }


    // When clicking on a header in the sidebar, this adjusts the threshold so
    // that it is located next to the header. This is so that header becomes
    // "current".
    function headerThresholdClick(event) {
        // See disableScroll description why this is done.
        disableScroll = true;
        setTimeout(() => {
            disableScroll = false;
        }, 100);
        // requestAnimationFrame is used to delay the update of the "current"
        // header until after the scroll is done, and the header is in the new
        // position.
        requestAnimationFrame(() => {
            requestAnimationFrame(() => {
                // Closest is needed because if it has child elements like <code>.
                const a = event.target.closest('a');
                const href = a.getAttribute('href');
                const targetId = href.substring(1);
                const targetElement = document.getElementById(targetId);
                if (targetElement) {
                    threshold = targetElement.getBoundingClientRect().bottom;
                    updateCurrentHeader();
                }
            });
        });
    }

    // Takes the nodes from the given head and copies them over to the
    // destination, along with some filtering.
    function filterHeader(source, dest) {
        const clone = source.cloneNode(true);
        clone.querySelectorAll('mark').forEach(mark => {
            mark.replaceWith(...mark.childNodes);
        });
        dest.append(...clone.childNodes);
    }

    // Scans page for headers and adds them to the sidebar.
    document.addEventListener('DOMContentLoaded', function() {
        const activeSection = document.querySelector('#mdbook-sidebar .active');
        if (activeSection === null) {
            return;
        }

        const main = document.getElementsByTagName('main')[0];
        headers = Array.from(main.querySelectorAll('h2, h3, h4, h5, h6'))
            .filter(h => h.id !== '' && h.children.length && h.children[0].tagName === 'A');

        if (headers.length === 0) {
            return;
        }

        // Build a tree of headers in the sidebar.

        const stack = [];

        const firstLevel = parseInt(headers[0].tagName.charAt(1));
        for (let i = 1; i < firstLevel; i++) {
            const ol = document.createElement('ol');
            ol.classList.add('section');
            if (stack.length > 0) {
                stack[stack.length - 1].ol.appendChild(ol);
            }
            stack.push({level: i + 1, ol: ol});
        }

        // The level where it will start folding deeply nested headers.
        const foldLevel = 3;

        for (let i = 0; i < headers.length; i++) {
            const header = headers[i];
            const level = parseInt(header.tagName.charAt(1));

            const currentLevel = stack[stack.length - 1].level;
            if (level > currentLevel) {
                // Begin nesting to this level.
                for (let nextLevel = currentLevel + 1; nextLevel <= level; nextLevel++) {
                    const ol = document.createElement('ol');
                    ol.classList.add('section');
                    const last = stack[stack.length - 1];
                    const lastChild = last.ol.lastChild;
                    // Handle the case where jumping more than one nesting
                    // level, which doesn't have a list item to place this new
                    // list inside of.
                    if (lastChild) {
                        lastChild.appendChild(ol);
                    } else {
                        last.ol.appendChild(ol);
                    }
                    stack.push({level: nextLevel, ol: ol});
                }
            } else if (level < currentLevel) {
                while (stack.length > 1 && stack[stack.length - 1].level > level) {
                    stack.pop();
                }
            }

            const li = document.createElement('li');
            li.classList.add('header-item');
            li.classList.add('expanded');
            if (level < foldLevel) {
                li.classList.add('expanded');
            }
            const span = document.createElement('span');
            span.classList.add('chapter-link-wrapper');
            const a = document.createElement('a');
            span.appendChild(a);
            a.href = '#' + header.id;
            a.classList.add('header-in-summary');
            filterHeader(header.children[0], a);
            a.addEventListener('click', headerThresholdClick);
            const nextHeader = headers[i + 1];
            if (nextHeader !== undefined) {
                const nextLevel = parseInt(nextHeader.tagName.charAt(1));
                if (nextLevel > level && level >= foldLevel) {
                    const toggle = document.createElement('a');
                    toggle.classList.add('chapter-fold-toggle');
                    toggle.classList.add('header-toggle');
                    toggle.addEventListener('click', () => {
                        li.classList.toggle('expanded');
                    });
                    const toggleDiv = document.createElement('div');
                    toggleDiv.textContent = '❱';
                    toggle.appendChild(toggleDiv);
                    span.appendChild(toggle);
                    headerToggles.push(li);
                }
            }
            li.appendChild(span);

            const currentParent = stack[stack.length - 1];
            currentParent.ol.appendChild(li);
        }

        const onThisPage = document.createElement('div');
        onThisPage.classList.add('on-this-page');
        onThisPage.append(stack[0].ol);
        const activeItemSpan = activeSection.parentElement;
        activeItemSpan.after(onThisPage);
    });

    document.addEventListener('DOMContentLoaded', reloadCurrentHeader);
    document.addEventListener('scroll', reloadCurrentHeader, { passive: true });
})();

